use rand::seq::SliceRandom;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tauri::{AppHandle, Emitter, Manager};
mod cloud;
mod media_scan;
mod timeline;
use super::media_export::{
    append_encoder_settings, encoder_candidates, normalized_codec, normalized_resolution,
    video_filter,
};
use timeline::{choose_candidates, SpeechPiece, Timeline};

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

#[derive(Debug, Deserialize, Clone)]
pub struct HighlightSegment {
    pub video_path: String,
    pub start_secs: f64,
    pub end_secs: f64,
}

#[derive(Clone)]
struct SegmentPlan {
    video_path: String,
    start_secs: f64,
    duration: f64,
    source_duration: f64,
    has_audio: bool,
}

fn clean_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace('\\', "/")
        .replace('\'', "'\\''")
}

fn resolve_media_binary(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    let resource_dir = app
        .path()
        .resource_dir()
        .map_err(|error| error.to_string())?;
    let resource_root = resource_dir.join("resources");
    let mut candidates = vec![resource_root.join(name)];
    if cfg!(target_os = "windows") {
        candidates.insert(0, resource_root.join(format!("{}.exe", name)));
    }
    if let Some(path) = candidates.into_iter().find(|path| path.is_file()) {
        return Ok(path);
    }
    // Development and macOS builds may provide FFmpeg through PATH instead of a bundled binary.
    Ok(PathBuf::from(name))
}

fn analysis_progress(app: &AppHandle, video_path: &str, stage: &str, percent: u32) {
    let _ = app.emit(
        "highlight-analysis-progress",
        json!({"videoPath": video_path, "stage": stage, "percent": percent}),
    );
}

#[tauri::command]
pub async fn analyze_highlight_video(
    app: AppHandle,
    video_path: String,
    api_key: Option<String>,
    gemini_key: Option<String>,
    analysis_language: Option<String>,
    min_secs: Option<f64>,
    max_secs: Option<f64>,
    target_count: Option<usize>,
) -> Result<Value, String> {
    if !Path::new(&video_path).is_file() {
        return Err("Source video not found.".into());
    }
    let ffmpeg_exe = resolve_media_binary(&app, "ffmpeg")?;
    let ffprobe_exe = resolve_media_binary(&app, "ffprobe")?;
    let info = media_scan::probe(&ffprobe_exe, &video_path)?;
    let duration = info.duration;
    let min_secs = min_secs
        .filter(|n| n.is_finite())
        .unwrap_or(30.0)
        .clamp(1.0, 600.0);
    let max_secs = max_secs
        .filter(|n| n.is_finite())
        .unwrap_or(90.0)
        .clamp(min_secs, 900.0);
    let count = target_count.unwrap_or(6).clamp(1, 20);
    let scan_app = app.clone();
    let scan_path = video_path.clone();
    let scan_binary = ffmpeg_exe.clone();
    let has_audio = info.audio;
    analysis_progress(&app, &video_path, "frames", 0);
    let (mut timeline, audio_ok) = tauri::async_runtime::spawn_blocking(move || {
        let mut timeline = Timeline::new(duration)?;
        let mut last = 0;
        media_scan::scan_video(&scan_binary, &scan_path, &mut timeline, |t| {
            let percent = (t / duration * 60.0).clamp(0.0, 60.0) as u32;
            if percent > last {
                last = percent;
                analysis_progress(&scan_app, &scan_path, "frames", percent);
            }
        })?;
        analysis_progress(&scan_app, &scan_path, "audio", 60);
        let audio_ok = if has_audio {
            media_scan::scan_audio(&scan_binary, &scan_path, &mut timeline, |t| {
                let percent = 60 + (t / duration * 15.0).clamp(0.0, 15.0) as u32;
                if percent > last {
                    last = percent;
                    analysis_progress(&scan_app, &scan_path, "audio", percent);
                }
            })
            .is_ok()
        } else {
            true
        };
        Ok::<_, String>((timeline, audio_ok))
    })
    .await
    .map_err(|error| error.to_string())??;

    let mut speech: Vec<SpeechPiece> = Vec::new();
    let mut word_count = 0;
    let mut speech_status = if info.audio { "off" } else { "noAudio" };
    if let Some(key) = api_key.as_deref().filter(|key| !key.trim().is_empty()) {
        if info.audio {
            analysis_progress(&app, &video_path, "speech", 75);
            let transcript =
                cloud::transcribe(&ffmpeg_exe, &video_path, duration, key.trim(), |t| {
                    analysis_progress(
                        &app,
                        &video_path,
                        "speech",
                        75 + (t / duration * 10.0).clamp(0.0, 10.0) as u32,
                    );
                })
                .await;
            word_count = transcript.words.len();
            timeline.add_word_edges(&transcript.words);
            speech_status = if transcript.complete {
                "complete"
            } else if transcript.pieces.is_empty() {
                "failed"
            } else {
                "partial"
            };
            timeline.add_speech(if transcript.words.is_empty() {
                &transcript.pieces
            } else {
                &transcript.words
            });
            speech = transcript.pieces;
        }
    }
    analysis_progress(&app, &video_path, "ranking", 85);
    let selected = choose_candidates(&timeline, &speech, min_secs, max_secs, count);
    let mut segments = Vec::with_capacity(selected.len());
    let mut vision_reviews = 0;
    let mut vision_frames = 0;
    let vision_key = gemini_key.as_deref().filter(|key| !key.trim().is_empty());
    for (index, candidate) in selected.iter().enumerate() {
        let transcript: String = speech
            .iter()
            .filter(|piece| piece.start < candidate.end && piece.end > candidate.start)
            .map(|piece| piece.text.as_str())
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(2500)
            .collect();
        let start = candidate.start.floor() as usize;
        let end = (candidate.end.ceil() as usize).min(timeline.seconds.len());
        let moments: Vec<Value> = (start..end).map(|second| {
            let data = &timeline.seconds[second];
            json!({"second": second, "frames": data.frames, "motion": data.motion(), "score": data.score(),
                "scenes": data.scenes, "audio": data.audio_ratio(), "dark": data.dark_ratio(), "speech": data.speech})
        }).collect();
        let mut score = candidate.score;
        let mut visual_summary = String::new();
        let mut visual_reason = String::new();
        if let Some(key) = vision_key {
            analysis_progress(
                &app,
                &video_path,
                "vision",
                85 + (index * 14 / selected.len().max(1)) as u32,
            );
            if let Ok(review) = cloud::review(
                &ffmpeg_exe,
                &video_path,
                candidate,
                &transcript,
                key.trim(),
                analysis_language.as_deref() != Some("en"),
            )
            .await
            {
                score = (score * 0.6 + review.score * 0.4).clamp(0.0, 1.0);
                visual_summary = review.summary;
                visual_reason = review.reason;
                vision_reviews += 1;
                vision_frames += review.frames;
            }
        }
        segments.push(json!({
            "id": format!("frame-{}", index + 1), "startSecs": candidate.start, "endSecs": candidate.end,
            "score": score, "localScore": candidate.score, "text": transcript,
            "visualSummary": visual_summary, "visualReason": visual_reason, "moments": moments,
            "sourceDuration": duration, "fps": info.fps
        }));
    }
    analysis_progress(&app, &video_path, "complete", 100);
    let vision_status = if vision_key.is_none() {
        "off"
    } else if selected.is_empty() {
        "noCandidates"
    } else if vision_reviews == selected.len() {
        "complete"
    } else if vision_reviews == 0 {
        "failed"
    } else {
        "partial"
    };
    Ok(json!({
        "success": true, "videoPath": video_path, "durationSecs": duration, "fps": info.fps,
        "frameCount": timeline.frame_times.len(), "scannedSeconds": timeline.seconds.iter().filter(|s| s.frames > 0).count(),
        "sceneCount": timeline.scene_times.len(), "audioWindows": timeline.audio_windows,
        "audioStatus": if !info.audio { "noAudio" } else if audio_ok { "complete" } else { "failed" },
        "speechStatus": speech_status, "wordCount": word_count, "visionStatus": vision_status, "visionFrames": vision_frames,
        "segments": segments
    }))
}

#[tauri::command]
pub async fn export_highlights(
    app: AppHandle,
    segments: Vec<HighlightSegment>,
    output_dir: String,
    output_mode: String,
    ratio: String,
    short_duration_mins: f64,
    short_ratio: String,
    random_script: bool,
    min_mins: f64,
    max_mins: f64,
    require_pillar: bool,
    use_gpu: bool,
    video_encoder: Option<String>,
    codec: Option<String>,
    resolution: Option<String>,
    hardware_mode: Option<String>,
    logo_path: String,
    logo_position: String,
    logo_size: i32,
) -> Result<Value, String> {
    if segments.is_empty() {
        return Err("Chưa có đoạn highlight để xuất.".to_string());
    }

    if segments.iter().any(|segment| {
        !Path::new(&segment.video_path).is_file()
            || !segment.start_secs.is_finite()
            || !segment.end_secs.is_finite()
            || segment.start_secs < 0.0
            || segment.end_secs <= segment.start_secs
    }) {
        return Err("One or more highlight timestamps or source paths are invalid.".into());
    }
    let valid_segments = segments;
    let ffmpeg_exe = resolve_media_binary(&app, "ffmpeg")?;
    let ffprobe_exe = resolve_media_binary(&app, "ffprobe")?;

    let output_path = if !output_dir.is_empty() && Path::new(&output_dir).is_dir() {
        PathBuf::from(output_dir)
    } else {
        Path::new(&valid_segments[0].video_path)
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf()
    };
    let normalized_mode = match output_mode.as_str() {
        "single-long" | "multiple-long" | "single-short" | "multiple-short" => output_mode.as_str(),
        _ => "multiple-long",
    };
    let is_short = normalized_mode.ends_with("short");
    let single_output = normalized_mode.starts_with("single");
    let kind = if is_short { "SHORT" } else { "LONG" };
    let output_ratio = if is_short {
        match short_ratio.as_str() {
            "16:9" | "9:16" | "3:4" | "1:1" | "4:3" => short_ratio.as_str(),
            _ => "original",
        }
    } else {
        match ratio.as_str() {
            "16:9" | "9:16" | "3:4" | "1:1" | "4:3" => ratio.as_str(),
            _ => "original",
        }
    };
    let codec = normalized_codec(codec.as_deref());
    let resolution = normalized_resolution(resolution.as_deref());
    let ratio_filter_value = video_filter(output_ratio, resolution);
    let short_duration_secs = (short_duration_mins.max(0.1) * 60.0).min(86_400.0);
    let min_secs = (min_mins.max(0.1) * 60.0).min(86_400.0);
    let max_secs = (max_mins.max(min_mins).max(0.1) * 60.0)
        .min(86_400.0)
        .max(min_secs);
    let has_logo = !logo_path.is_empty() && Path::new(&logo_path).is_file();
    let hardware_mode = hardware_mode.unwrap_or_else(|| "max".to_string());

    let mut media_cache: HashMap<String, media_scan::MediaInfo> = HashMap::new();
    let mut plans = Vec::new();
    for segment in &valid_segments {
        if !media_cache.contains_key(&segment.video_path) {
            media_cache.insert(
                segment.video_path.clone(),
                media_scan::probe(&ffprobe_exe, &segment.video_path)?,
            );
        }
        let info = &media_cache[&segment.video_path];
        if segment.end_secs > info.duration + 0.000_01 || segment.start_secs >= info.duration {
            return Err(format!(
                "Cut is outside source duration ({:.3}s): {}",
                info.duration, segment.video_path
            ));
        }
        plans.push(SegmentPlan {
            video_path: segment.video_path.clone(),
            start_secs: segment.start_secs,
            duration: segment.end_secs.min(info.duration) - segment.start_secs,
            source_duration: info.duration,
            has_audio: info.audio
                && segment.start_secs < info.audio_end
                && segment.end_secs > info.audio_start,
        });
    }

    let mut groups: Vec<Vec<usize>> = Vec::new();
    if single_output {
        let mut group: Vec<usize> = (0..plans.len()).collect();
        if random_script {
            let mut rng = rand::thread_rng();
            group.shuffle(&mut rng);
            if require_pillar {
                group.sort_by_key(|index| {
                    if plans[*index].source_duration > 600.0 {
                        0
                    } else {
                        1
                    }
                });
            }
        }
        groups.push(group);
    } else if random_script {
        let mut pillars = Vec::new();
        let mut regular = Vec::new();
        for (index, plan) in plans.iter().enumerate() {
            if require_pillar && plan.source_duration > 600.0 {
                pillars.push(index);
            } else {
                regular.push(index);
            }
        }
        let mut rng = rand::thread_rng();
        pillars.shuffle(&mut rng);
        regular.shuffle(&mut rng);
        while !pillars.is_empty() || !regular.is_empty() {
            let mut group = Vec::new();
            let mut total = 0.0;
            if require_pillar {
                if let Some(index) = pillars.pop() {
                    total += plans[index].duration;
                    group.push(index);
                }
            }
            loop {
                let next = regular
                    .pop()
                    .map(|index| (index, false))
                    .or_else(|| pillars.pop().map(|index| (index, true)));
                let Some((index, was_pillar)) = next else {
                    break;
                };
                let duration = plans[index].duration;
                if !group.is_empty()
                    && total + duration
                        > max_secs.min(if is_short {
                            short_duration_secs
                        } else {
                            max_secs
                        })
                {
                    if was_pillar {
                        pillars.push(index);
                    } else {
                        regular.push(index);
                    }
                    break;
                }
                total += duration;
                group.push(index);
                if total >= min_secs {
                    break;
                }
            }
            if group.is_empty() {
                if let Some(index) = regular.pop().or_else(|| pillars.pop()) {
                    group.push(index);
                }
            }
            if !group.is_empty() {
                groups.push(group);
            }
        }
    } else {
        groups = (0..plans.len()).map(|index| vec![index]).collect();
    }
    if groups.is_empty() {
        return Err("Không tạo được kịch bản highlight.".to_string());
    }

    // Never shorten reviewed intervals just to fit a Shorts cap. The user can
    // adjust selection or duration explicitly instead of losing a sentence.
    if is_short
        && groups.iter().any(|group| {
            group.iter().map(|i| plans[*i].duration).sum::<f64>() > short_duration_secs + 0.000_01
        })
    {
        return Err("Selected cuts exceed the configured short-video duration. Adjust the cuts or duration before export.".into());
    }
    // For combined outputs normalize every clip to the same canvas, frame
    // rate, time base and audio format, including sources without audio.
    let combined = groups.iter().any(|group| group.len() > 1);
    let ratio_filter_value = if combined {
        let first = &media_cache[&plans[0].video_path];
        let height = match resolution {
            "4k" => 2160,
            "1080p" => 1080,
            _ => first.height.max(2),
        };
        let aspect = match output_ratio {
            "16:9" => 16.0 / 9.0,
            "9:16" => 9.0 / 16.0,
            "3:4" => 3.0 / 4.0,
            "4:3" => 4.0 / 3.0,
            "1:1" => 1.0,
            _ => f64::from(first.width.max(2)) / f64::from(first.height.max(2)),
        };
        let height = height.clamp(2, 4320) / 2 * 2;
        let width = ((f64::from(height) * aspect).round() as u32).clamp(2, 7680) / 2 * 2;
        let (width, height) = if let Some((w, h)) =
            super::media_export::target_dimensions(output_ratio, resolution)
                .filter(|_| resolution != "original")
        {
            (w, h)
        } else {
            (width, height)
        };
        let fps = first.fps.clamp(1.0, 120.0);
        let normalization = format!("scale={width}:{height}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={fps:.6}");
        Some(match ratio_filter_value {
            Some(filter) => format!("{filter},{normalization}"),
            None => normalization,
        })
    } else {
        ratio_filter_value
    };

    let stamp = format!(
        "{}_{:08x}",
        chrono::Utc::now().timestamp_millis(),
        rand::random::<u32>()
    );
    let scenario_scripts: Vec<Value> = groups.iter().enumerate().map(|(index, group)| {
        let output = if single_output { output_path.join(format!("HIGHLIGHT_{}_{}_{}.mp4", kind, output_ratio.replace(':', "x"), stamp)) } else { output_path.join(format!("HIGHLIGHT_{}_{}_{}_{:03}.mp4", kind, output_ratio.replace(':', "x"), stamp, index + 1)) };
        let total_duration: f64 = group.iter().map(|item| plans[*item].duration).sum();
        let children: Vec<Value> = group.iter().map(|item| json!({ "name": Path::new(&plans[*item].video_path).file_name().unwrap_or_default().to_string_lossy(), "path": plans[*item].video_path, "durationSecs": plans[*item].duration, "startSecs": plans[*item].start_secs, "endSecs": plans[*item].start_secs + plans[*item].duration })).collect();
        json!({ "outputName": output.file_name().unwrap_or_default().to_string_lossy(), "outputPath": output.to_string_lossy(), "type": if is_short { "short" } else { "long" }, "format": "MP4", "ratio": output_ratio, "codec": codec, "resolution": resolution, "durationSecs": total_duration, "children": children })
    }).collect();
    let _ = app.emit(
        "join-scenario",
        json!({ "scope": "highlight", "scripts": scenario_scripts }),
    );

    let encoders = encoder_candidates(use_gpu, codec, video_encoder);

    let mut chosen_encoder: Option<String> = None;
    let mut temporary_paths: Vec<Option<PathBuf>> = vec![None; plans.len()];
    let _ = app.emit(
        "join-progress",
        json!({ "message": "Highlight: đang cắt các đoạn đã chọn...", "percent": 0 }),
    );
    for (index, plan) in plans.iter().enumerate() {
        let temp_path = output_path.join(format!(
            ".creator_hub_highlight_{}_{}.mp4",
            stamp,
            index + 1
        ));
        let start_arg = format!("{:.6}", plan.start_secs);
        let duration_arg = format!("{:.6}", plan.duration);
        let run_encoder = |encoder: &str| -> Result<std::process::Output, String> {
            let mut command = media_scan::command(&ffmpeg_exe);
            // Accurate input seek discards decoded frames before the requested
            // timestamp. Re-encoding, not keyframe stream copy, is mandatory.
            command
                .args([
                    "-nostdin",
                    "-y",
                    "-v",
                    "warning",
                    "-ss",
                    &start_arg,
                    "-accurate_seek",
                    "-i",
                ])
                .arg(&plan.video_path);
            if has_logo {
                command.args(["-loop", "1", "-i"]).arg(&logo_path);
            }
            let silent = combined && !plan.has_audio;
            if silent {
                command.args(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"]);
            }
            if has_logo {
                let overlay = match logo_position.as_str() {
                    "center" => "(main_w-overlay_w)/2:(main_h-overlay_h)/2",
                    "top-right" => "main_w-overlay_w-25:25",
                    "bottom-left" => "25:main_h-overlay_h-25",
                    "bottom-right" => "main_w-overlay_w-25:main_h-overlay_h-25",
                    _ => "25:25",
                };
                let base = ratio_filter_value.as_deref().unwrap_or("format=yuv420p");
                let size = logo_size.max(1);
                let filter = format!("[0:V:0]{}[highlight_bg];[1:v]scale={}:-1[highlight_logo];[highlight_bg][highlight_logo]overlay={}:shortest=1[highlight_video]", base, size, overlay);
                command.args(["-filter_complex", &filter, "-map", "[highlight_video]"]);
            } else {
                if let Some(filter) = ratio_filter_value.as_deref() {
                    command.args(["-vf", filter]);
                }
                command.args(["-map", "0:V:0"]);
            }
            if silent {
                command.args(["-map", if has_logo { "2:a:0" } else { "1:a:0" }]);
            } else if plan.has_audio {
                command.args(["-map", "0:a:0"]);
            }
            if plan.has_audio || silent {
                command.args([
                    "-af",
                    "aresample=async=1:first_pts=0,apad",
                    "-ar",
                    "48000",
                    "-ac",
                    "2",
                ]);
            }
            append_encoder_settings(&mut command, encoder, &hardware_mode);
            // Output duration follows all inputs; never -shortest (which
            // silently truncated video when the source audio track ended).
            command
                .args([
                    "-t",
                    &duration_arg,
                    "-fps_mode",
                    "passthrough",
                    "-video_track_timescale",
                    "90000",
                    "-movflags",
                    "+faststart",
                ])
                .arg(&temp_path)
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            command.output().map_err(|error| error.to_string())
        };

        let mut last_error = String::new();
        let mut rendered = false;
        let available = if combined {
            chosen_encoder
                .as_ref()
                .map(|e| vec![e.clone()])
                .unwrap_or_else(|| encoders.clone())
        } else {
            encoders.clone()
        };
        for encoder in &available {
            let result = run_encoder(encoder)?;
            if result.status.success() {
                rendered = true;
                if combined {
                    chosen_encoder = Some(encoder.clone());
                }
                break;
            }
            last_error = String::from_utf8_lossy(&result.stderr).trim().to_string();
        }
        if !rendered {
            return Err(if last_error.is_empty() {
                format!("Không thể cắt highlight {}.", index + 1)
            } else {
                last_error
            });
        }
        temporary_paths[index] = Some(temp_path);
        let percent = (((index + 1) as f64 / plans.len() as f64) * 70.0) as u32;
        let _ = app.emit("join-progress", json!({ "message": format!("Highlight: đã xử lý {}/{} đoạn...", index + 1, plans.len()), "percent": percent }));
    }

    let mut output_paths = Vec::new();
    for (index, group) in groups.iter().enumerate() {
        let final_path = if single_output {
            output_path.join(format!(
                "HIGHLIGHT_{}_{}_{}.mp4",
                kind,
                output_ratio.replace(':', "x"),
                stamp
            ))
        } else {
            output_path.join(format!(
                "HIGHLIGHT_{}_{}_{}_{:03}.mp4",
                kind,
                output_ratio.replace(':', "x"),
                stamp,
                index + 1
            ))
        };
        let can_rename = group.len() == 1;
        let first_temp = temporary_paths[group[0]]
            .clone()
            .ok_or_else(|| "Thiếu tệp tạm highlight.".to_string())?;
        if can_rename {
            fs::rename(&first_temp, &final_path).map_err(|error| error.to_string())?;
        } else {
            let list_path = output_path.join(format!(
                ".creator_hub_highlight_list_{}_{}.txt",
                stamp, index
            ));
            let list_content: String = group
                .iter()
                .filter_map(|item| temporary_paths[*item].as_ref())
                .map(|path| format!("file '{}'\n", clean_path(path)))
                .collect();
            fs::write(&list_path, list_content).map_err(|error| error.to_string())?;
            let mut command = Command::new(&ffmpeg_exe);
            #[cfg(target_os = "windows")]
            command.creation_flags(0x08000000);
            command
                .args(["-y", "-v", "warning", "-f", "concat", "-safe", "0", "-i"])
                .arg(&list_path);
            command
                .args(["-c", "copy", "-movflags", "+faststart"])
                .arg(&final_path)
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            let output = command.output().map_err(|error| error.to_string())?;
            let _ = fs::remove_file(&list_path);
            if !output.status.success() {
                return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
            }
            for item in group {
                if let Some(path) = &temporary_paths[*item] {
                    let _ = fs::remove_file(path);
                }
            }
        }
        output_paths.push(final_path.to_string_lossy().to_string());
    }

    let _ = app.emit(
        "join-progress",
        json!({ "message": "Đã hoàn thành highlight.", "percent": 100 }),
    );
    Ok(
        json!({ "success": true, "paths": output_paths, "scripts": scenario_scripts, "message": format!("Đã xuất {} highlight {}.", output_paths.len(), if is_short { "ngắn" } else { "dài" }) }),
    )
}
