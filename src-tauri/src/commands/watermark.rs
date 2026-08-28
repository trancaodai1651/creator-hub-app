use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use super::media_export::{append_encoder_settings, encoder_candidates, normalized_codec, normalized_resolution, target_dimensions, video_filter};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

fn hidden(command: &mut Command) {
    #[cfg(target_os = "windows")]
    command.creation_flags(0x08000000);
}

fn resolve_binary(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let bundled = app
        .path()
        .resource_dir()
        .ok()
        .map(|dir| dir.join(if cfg!(target_os = "windows") { format!("{name}.exe") } else { name.to_string() }));
    if let Some(path) = bundled.filter(|path| path.is_file()) { return Ok(path); }

    let path_name = if cfg!(target_os = "windows") { format!("{name}.exe") } else { name.to_string() };
    let mut probe = Command::new(&path_name);
    hidden(&mut probe);
    if probe.arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok() {
        return Ok(PathBuf::from(path_name));
    }
    Err(format!("Không tìm thấy {name}. Hãy cài FFmpeg hoặc đặt binary vào resources."))
}

fn probe_duration(ffprobe: &Path, input: &Path) -> f64 {
    let mut command = Command::new(ffprobe);
    hidden(&mut command);
    command.args(["-v", "error", "-show_entries", "format=duration", "-of", "default=noprint_wrappers=1:nokey=1"]).arg(input);
    command.output().ok()
        .and_then(|output| String::from_utf8_lossy(&output.stdout).trim().parse::<f64>().ok())
        .filter(|duration| duration.is_finite() && *duration > 0.0)
        .unwrap_or_default()
}

fn clamp(value: f64) -> f64 { value.max(0.0).min(1.0) }

fn build_filter(ratio: &str, resolution: &str, fit_mode: &str, logo_size: i32, x: f64, y: f64) -> String {
    let base = if fit_mode == "fit" {
        if let Some((width, height)) = target_dimensions(ratio, resolution) {
            format!("scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1")
        } else {
            video_filter(ratio, resolution).unwrap_or_else(|| "scale=trunc(iw/2)*2:trunc(ih/2)*2,setsar=1".to_string())
        }
    } else {
        video_filter(ratio, resolution).unwrap_or_else(|| "scale=trunc(iw/2)*2:trunc(ih/2)*2,setsar=1".to_string())
    };
    format!("[0:v]{base}[background];[1:v]scale={logo_size}:-1[watermark];[background][watermark]overlay=x='(main_w-overlay_w)*{x:.6}':y='(main_h-overlay_h)*{y:.6}':eof_action=repeat[outv]")
}

fn timestamp() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|value| value.as_millis()).unwrap_or_default()
}

fn next_output_path(target_dir: &Path, stem: &str, ratio_name: &str) -> PathBuf {
    let base = target_dir.join(format!("WATERMARK_{}_{}.mp4", stem, ratio_name));
    if !base.exists() { return base; }
    for index in 2..10_000 {
        let candidate = target_dir.join(format!("WATERMARK_{}_{}_{}.mp4", stem, ratio_name, index));
        if !candidate.exists() { return candidate; }
    }
    target_dir.join(format!("WATERMARK_{}_{}_{}.mp4", stem, ratio_name, timestamp()))
}

#[tauri::command]
pub async fn watermark_video(
    app: AppHandle,
    input_path: String,
    logo_path: String,
    output_dir: String,
    ratio: String,
    fit_mode: String,
    position_x: f64,
    position_y: f64,
    logo_size: i32,
    use_gpu: bool,
    video_encoder: Option<String>,
    codec: Option<String>,
    resolution: Option<String>,
    hardware_mode: String,
) -> Result<Value, String> {
    let input = Path::new(&input_path);
    let logo = Path::new(&logo_path);
    if !input.is_file() { return Err("Không tìm thấy video đầu vào.".to_string()); }
    if !logo.is_file() { return Err("Không tìm thấy ảnh watermark.".to_string()); }
    if ratio != "original" && target_dimensions(&ratio, "original").is_none() { return Err("Tỉ lệ khung hình không hợp lệ.".to_string()); }
    if !["fill", "fit"].contains(&fit_mode.as_str()) { return Err("Chế độ khung hình không hợp lệ.".to_string()); }
    if !(50..=800).contains(&logo_size) { return Err("Kích thước watermark phải từ 50 đến 800 px.".to_string()); }

    let ffmpeg = resolve_binary(&app, "ffmpeg")?;
    let ffprobe = resolve_binary(&app, "ffprobe")?;
    let duration = probe_duration(&ffprobe, input);
    if duration <= 0.0 { return Err("Không đọc được thời lượng video đầu vào.".to_string()); }
    let duration_arg = format!("{duration:.3}");
    let codec = normalized_codec(codec.as_deref());
    let resolution = normalized_resolution(resolution.as_deref());
    let target_dir = if output_dir.trim().is_empty() {
        input.parent().unwrap_or_else(|| Path::new(".")).to_path_buf()
    } else {
        PathBuf::from(&output_dir)
    };
    fs::create_dir_all(&target_dir).map_err(|error| format!("Không tạo được thư mục lưu: {error}"))?;
    let stem = input.file_stem().unwrap_or_default().to_string_lossy();
    let ratio_name = ratio.replace(':', "x");
    let output_path = next_output_path(&target_dir, &stem, &ratio_name);
    let filter = build_filter(&ratio, resolution, &fit_mode, logo_size, clamp(position_x), clamp(position_y));
    let mut candidates = encoder_candidates(use_gpu, codec, video_encoder);
    if candidates.is_empty() { candidates.push("libx264".to_string()); }
    let mut last_error = String::new();

    for (index, encoder) in candidates.iter().enumerate() {
        let _ = app.emit("watermark-progress", json!({ "percent": 5, "message": format!("Đang chuẩn bị kết xuất bằng {encoder}...") }));
        let mut command = Command::new(&ffmpeg);
        hidden(&mut command);
        command.args(["-y", "-hide_banner", "-v", "warning", "-progress", "pipe:2", "-nostats"])
            .arg("-i").arg(input)
            .args(["-loop", "1", "-i"])
            .arg(logo)
            .args(["-filter_complex", filter.as_str(), "-map", "[outv]", "-map", "0:a?"]);
        if hardware_mode == "low" { command.args(["-threads", "2"]); }
        if hardware_mode == "balanced" { command.args(["-threads", "4"]); }
        append_encoder_settings(&mut command, encoder, &hardware_mode);
        command.args(["-shortest", "-t", duration_arg.as_str()]);
        command.arg(&output_path).stdout(Stdio::null()).stderr(Stdio::piped());
        let mut child = command.spawn().map_err(|error| error.to_string())?;
        let stderr = child.stderr.take().ok_or_else(|| "Không đọc được tiến trình FFmpeg.".to_string())?;
        let app_for_progress = app.clone();
        let stderr_lines = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
        let lines_for_thread = Arc::clone(&stderr_lines);
        let reader = BufReader::new(stderr);
        std::thread::spawn(move || {
            for line in reader.lines().flatten() {
                if let Some(value) = line.strip_prefix("out_time_us=") {
                    if let Ok(micros) = value.trim().parse::<f64>() {
                        let percent = (5.0 + ((micros / 1_000_000.0).min(95.0) / 95.0 * 90.0)) as u32;
                        let _ = app_for_progress.emit("watermark-progress", json!({ "percent": percent, "message": "Đang kết xuất watermark..." }));
                    }
                } else if !line.trim().is_empty() && !line.contains('=') {
                    if let Ok(mut errors) = lines_for_thread.lock() {
                        errors.push(line);
                        if errors.len() > 6 { errors.remove(0); }
                    }
                }
            }
        });
        let status = child.wait().map_err(|error| error.to_string())?;
        if status.success() {
            let _ = app.emit("watermark-progress", json!({ "percent": 100, "message": "Đã xuất watermark thành công." }));
            return Ok(json!({ "success": true, "path": output_path.to_string_lossy(), "encoder": encoder, "fallback": index > 0, "message": format!("Đã lưu {}.", output_path.file_name().unwrap_or_default().to_string_lossy()) }));
        }
        last_error = stderr_lines.lock().ok().map(|errors| errors.join(" | ")).filter(|value| !value.is_empty()).unwrap_or_else(|| format!("FFmpeg kết thúc với mã {}.", status.code().unwrap_or(1)));
        let _ = fs::remove_file(&output_path);
    }

    let _ = app.emit("watermark-progress", json!({ "percent": 0, "message": "Kết xuất watermark thất bại." }));
    Err(format!("Không thể kết xuất watermark: {last_error} (mã tác vụ {})", timestamp()))
}
