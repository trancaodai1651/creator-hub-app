use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use tauri::{AppHandle, Emitter, Manager};

use super::media_export::{append_encoder_settings, encoder_candidates, normalized_codec, normalized_resolution, video_filter};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[tauri::command]
pub async fn export_short_version(
    app: AppHandle,
    video_paths: Vec<String>,
    output_dir: String,
    short_duration_mins: f64,
    short_ratio: String,
    logo_path: String,
    logo_position: String,
    logo_size: i32,
    use_gpu: bool,
    video_encoder: Option<String>,
    codec: Option<String>,
    resolution: Option<String>,
    hardware_mode: Option<String>,
) -> Result<Value, String> {
    if video_paths.is_empty() { return Err("Không có video đầu vào để xuất bản ngắn.".to_string()); }
    let valid_paths: Vec<&String> = video_paths.iter().filter(|path| Path::new(path).is_file()).collect();
    if valid_paths.is_empty() { return Err("Không tìm thấy video đầu vào hợp lệ.".to_string()); }
    let _ = app.emit("join-progress", json!({ "message": "Bản dài đã xong, đang xuất bản ngắn theo cùng kịch bản...", "percent": 0 }));

    let resource_dir = app.path().resource_dir().map_err(|error| error.to_string())?;
    let ffmpeg_exe = resource_dir.join("resources").join(if cfg!(target_os = "windows") { "ffmpeg.exe" } else { "ffmpeg" });
    if !ffmpeg_exe.is_file() { return Err("Không tìm thấy FFmpeg đi kèm ứng dụng.".to_string()); }
    let final_output_dir = if !output_dir.is_empty() && Path::new(&output_dir).is_dir() { PathBuf::from(output_dir) } else { Path::new(valid_paths[0]).parent().unwrap_or_else(|| Path::new(".")).to_path_buf() };
    fs::create_dir_all(&final_output_dir).map_err(|error| error.to_string())?;

    let stamp = chrono::Utc::now().timestamp_millis();
    let list_path = final_output_dir.join(format!("creator_hub_short_list_{stamp}.txt"));
    let ratio = match short_ratio.as_str() { "16:9" | "9:16" | "3:4" | "1:1" | "4:3" => short_ratio.as_str(), _ => "original" };
    let resolution = normalized_resolution(resolution.as_deref());
    let codec = normalized_codec(codec.as_deref());
    let filter = video_filter(ratio, resolution);
    let list_content: String = valid_paths.iter().map(|path| format!("file '{}'\n", path.replace('\\', "/").replace('\'', "'\\''"))).collect();
    fs::write(&list_path, list_content).map_err(|error| error.to_string())?;

    let duration_secs = (short_duration_mins.max(0.1) * 60.0).min(86_400.0);
    let output_path = final_output_dir.join(format!("SHORT_VIDEO_{}_{}s_{}.mp4", ratio.replace(':', "x"), duration_secs.round() as u64, stamp));
    let has_logo = !logo_path.is_empty() && Path::new(&logo_path).is_file();
    let hardware_mode = hardware_mode.unwrap_or_else(|| "max".to_string());
    let encoders = encoder_candidates(use_gpu, codec, video_encoder);

    let scenario_children: Vec<Value> = valid_paths.iter().map(|path| json!({ "name": Path::new(path).file_name().unwrap_or_default().to_string_lossy(), "path": path, "durationSecs": Value::Null })).collect();
    let scenario_scripts = vec![json!({ "outputName": output_path.file_name().unwrap_or_default().to_string_lossy(), "outputPath": output_path.to_string_lossy(), "type": "short", "format": "MP4", "ratio": ratio, "codec": codec, "resolution": resolution, "durationSecs": duration_secs, "children": scenario_children })];
    let _ = app.emit("join-scenario", json!({ "scope": "joiner-short", "scripts": scenario_scripts }));

    let run_encoder = |encoder: &str| -> Result<Output, String> {
        let mut command = Command::new(&ffmpeg_exe);
        #[cfg(target_os = "windows")]
        command.creation_flags(0x08000000);
        command.args(["-y", "-v", "warning", "-f", "concat", "-safe", "0", "-i"]).arg(&list_path);
        if has_logo {
            command.args(["-loop", "1", "-i"]).arg(&logo_path);
            let overlay = match logo_position.as_str() { "center" => "(main_w-overlay_w)/2:(main_h-overlay_h)/2", "top-right" => "main_w-overlay_w-25:25", "bottom-left" => "25:main_h-overlay_h-25", "bottom-right" => "main_w-overlay_w-25:main_h-overlay_h-25", _ => "25:25" };
            let base = filter.as_deref().unwrap_or("format=yuv420p");
            let size = logo_size.max(1);
            let overlay_filter = format!("[0:v]{base}[short_bg];[1:v]scale={size}:-1[short_logo];[short_bg][short_logo]overlay={overlay}[short_video]");
            command.args(["-filter_complex", overlay_filter.as_str(), "-map", "[short_video]", "-map", "0:a?"]);
        } else if let Some(filter) = filter.as_deref() {
            command.args(["-vf", filter, "-map", "0:v:0", "-map", "0:a?"]);
        } else {
            command.args(["-map", "0:v:0", "-map", "0:a?"]);
        }
        let duration_arg = format!("{duration_secs:.3}");
        command.args(["-t", duration_arg.as_str()]);
        append_encoder_settings(&mut command, encoder, &hardware_mode);
        command.args(["-movflags", "+faststart"]).arg(&output_path).stdout(Stdio::null()).stderr(Stdio::piped());
        command.output().map_err(|error| error.to_string())
    };

    let mut final_output: Option<Output> = None;
    let mut last_error = String::new();
    for encoder in &encoders {
        let result = run_encoder(encoder)?;
        if result.status.success() { final_output = Some(result); break; }
        last_error = String::from_utf8_lossy(&result.stderr).trim().to_string();
    }
    let _ = fs::remove_file(&list_path);
    if final_output.is_none() { return Err(if last_error.is_empty() { "FFmpeg không thể xuất bản ngắn.".to_string() } else { last_error }); }
    let _ = app.emit("join-progress", json!({ "message": "Đã hoàn thành bản dài và bản ngắn.", "percent": 100 }));
    Ok(json!({ "success": true, "path": output_path.to_string_lossy(), "scripts": scenario_scripts, "message": format!("Đã xuất thêm bản ngắn {} ({:.1} phút).", ratio, short_duration_mins.max(0.1)) }))
}
