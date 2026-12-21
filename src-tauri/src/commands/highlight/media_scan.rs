use super::timeline::{Timeline, AUDIO_FILTER, VIDEO_FILTER};
use serde_json::Value;
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::{
    io::BufReader,
    path::Path,
    process::{Command, Stdio},
};

#[derive(Debug, Clone)]
pub struct MediaInfo {
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub audio: bool,
    pub audio_start: f64,
    pub audio_end: f64,
}

pub fn command(binary: &Path) -> Command {
    let mut command = Command::new(binary);
    #[cfg(target_os = "windows")]
    command.creation_flags(0x08000000);
    command
}

fn number(value: &Value) -> Option<f64> {
    value
        .as_f64()
        .or_else(|| value.as_str()?.parse().ok())
        .filter(|n| n.is_finite())
}

fn rate(value: &Value) -> Option<f64> {
    let (a, b) = value.as_str()?.split_once('/')?;
    let fps = a.parse::<f64>().ok()? / b.parse::<f64>().ok()?;
    (fps.is_finite() && fps > 0.0).then_some(fps)
}

pub fn probe(ffprobe: &Path, path: &str) -> Result<MediaInfo, String> {
    let output = command(ffprobe)
        .args([
            "-v",
            "error",
            "-show_streams",
            "-show_format",
            "-of",
            "json",
            path,
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("FFprobe could not inspect source video.".into());
    }
    let data: Value = serde_json::from_slice(&output.stdout).map_err(|e| e.to_string())?;
    let streams = data["streams"].as_array().ok_or("No media streams.")?;
    let video = streams
        .iter()
        .find(|s| {
            s["codec_type"] == "video" && s["disposition"]["attached_pic"].as_i64() != Some(1)
        })
        .ok_or("No video stream.")?;
    let duration = number(&data["format"]["duration"])
        .or_else(|| number(&video["duration"]))
        .filter(|v| *v > 0.0)
        .ok_or("Unknown video duration.")?;
    // When both are known, exclude audio-only tail; preserve a video stream's
    // positive offset relative to the container origin.
    let origin = number(&data["format"]["start_time"]).unwrap_or(0.0);
    let offset = (number(&video["start_time"]).unwrap_or(origin) - origin).max(0.0);
    let duration = number(&video["duration"])
        .filter(|n| *n > 0.0)
        .map(|n| duration.min(n + offset))
        .unwrap_or(duration);
    let audio = streams.iter().find(|s| s["codec_type"] == "audio");
    let audio_start = audio
        .and_then(|s| number(&s["start_time"]))
        .map(|n| (n - origin).max(0.0))
        .unwrap_or(0.0);
    let audio_end = audio
        .and_then(|s| number(&s["duration"]))
        .map(|n| (audio_start + n).min(duration))
        .unwrap_or(duration);
    Ok(MediaInfo {
        duration,
        width: video["width"].as_u64().unwrap_or(0) as u32,
        height: video["height"].as_u64().unwrap_or(0) as u32,
        fps: rate(&video["avg_frame_rate"])
            .or_else(|| rate(&video["r_frame_rate"]))
            .unwrap_or(30.0),
        audio: audio.is_some(),
        audio_start,
        audio_end,
    })
}

pub fn scan_video(
    ffmpeg: &Path,
    path: &str,
    timeline: &mut Timeline,
    progress: impl FnMut(f64),
) -> Result<(), String> {
    // No fps filter or frame selection: every decoded presentation frame is
    // measured. Only the analysis image is resized, not the exported video.
    let mut child = command(ffmpeg)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-i",
            path,
            "-map",
            "0:V:0",
            "-an",
            "-sn",
            "-dn",
            "-vf",
            VIDEO_FILTER,
            "-fps_mode",
            "passthrough",
            "-f",
            "null",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let reader = BufReader::new(
        child
            .stdout
            .take()
            .ok_or("Missing FFmpeg metadata stream.")?,
    );
    let parsed = timeline.scan_video(reader, progress);
    let status = child.wait().map_err(|e| e.to_string())?;
    parsed?;
    if !status.success() || timeline.frame_times.is_empty() {
        return Err("FFmpeg frame analysis failed; no complete results.".into());
    }
    Ok(())
}

pub fn scan_audio(
    ffmpeg: &Path,
    path: &str,
    timeline: &mut Timeline,
    progress: impl FnMut(f64),
) -> Result<(), String> {
    let mut child = command(ffmpeg)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-i",
            path,
            "-map",
            "0:a:0",
            "-vn",
            "-sn",
            "-dn",
            "-af",
            AUDIO_FILTER,
            "-f",
            "null",
            "-",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    let reader = BufReader::new(
        child
            .stdout
            .take()
            .ok_or("Missing FFmpeg audio metadata stream.")?,
    );
    let parsed = timeline.scan_audio(reader, progress);
    let status = child.wait().map_err(|e| e.to_string())?;
    parsed?;
    if !status.success() || timeline.audio_windows == 0 {
        return Err("FFmpeg audio analysis failed.".into());
    }
    Ok(())
}
