use std::process::Command;

pub fn normalized_codec(value: Option<&str>) -> &'static str {
    match value.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "h265" | "hevc" | "h.265" => "h265",
        _ => "h264",
    }
}

pub fn normalized_resolution(value: Option<&str>) -> &'static str {
    match value.unwrap_or_default().trim().to_ascii_lowercase().as_str() {
        "4k" | "2160p" => "4k",
        "1080p" | "1080" => "1080p",
        _ => "original",
    }
}

pub fn target_dimensions(ratio: &str, resolution: &str) -> Option<(u32, u32)> {
    let multiplier = if resolution == "4k" { 2 } else { 1 };
    let base = match ratio {
        "16:9" => (1920, 1080),
        "9:16" => (1080, 1920),
        "3:4" => (1080, 1440),
        "4:3" => (1440, 1080),
        "1:1" => (1080, 1080),
        _ => return None,
    };
    Some((base.0 * multiplier, base.1 * multiplier))
}

pub fn video_filter(ratio: &str, resolution: &str) -> Option<String> {
    let ratio = if ratio.is_empty() { "original" } else { ratio };
    let resolution = normalized_resolution(Some(resolution));
    if ratio == "original" {
        return match resolution {
            "1080p" => Some("scale=-2:1080,setsar=1".to_string()),
            "4k" => Some("scale=-2:2160,setsar=1".to_string()),
            _ => None,
        };
    }

    let dimensions = target_dimensions(ratio, resolution);
    if let Some((width, height)) = dimensions {
        if resolution == "original" {
            let aspect = width as f64 / height as f64;
            return Some(format!(
                "crop=if(gte(iw/ih,{aspect:.8}),ih*{aspect:.8},iw):if(gte(iw/ih,{aspect:.8}),ih,iw/{aspect:.8}),scale=trunc(iw/2)*2:trunc(ih/2)*2,setsar=1"
            ));
        }
        return Some(format!(
            "scale={width}:{height}:force_original_aspect_ratio=increase,crop={width}:{height},setsar=1"
        ));
    }
    None
}

pub fn encoder_candidates(use_gpu: bool, codec: &str, custom: Option<String>) -> Vec<String> {
    if let Some(value) = custom.filter(|value| !value.trim().is_empty()) {
        let fallback = if codec == "h265" { "libx265" } else { "libx264" };
        return vec![value, fallback.to_string()];
    }
    if !use_gpu {
        return vec![if codec == "h265" { "libx265" } else { "libx264" }.to_string()];
    }
    if codec == "h265" {
        if cfg!(target_os = "windows") {
            vec!["hevc_nvenc", "hevc_qsv", "hevc_amf", "libx265"].into_iter().map(String::from).collect()
        } else if cfg!(target_os = "macos") {
            vec!["hevc_videotoolbox", "libx265"].into_iter().map(String::from).collect()
        } else {
            vec!["libx265".to_string()]
        }
    } else if cfg!(target_os = "windows") {
        vec!["h264_nvenc", "h264_qsv", "h264_amf", "libx264"].into_iter().map(String::from).collect()
    } else if cfg!(target_os = "macos") {
        vec!["h264_videotoolbox", "libx264"].into_iter().map(String::from).collect()
    } else {
        vec!["libx264".to_string()]
    }
}

pub fn append_encoder_settings(command: &mut Command, encoder: &str, hardware_mode: &str) {
    command.args(["-c:v", encoder, "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k"]);
    match encoder {
        "h264_nvenc" | "hevc_nvenc" => match hardware_mode {
            "low" => command.args(["-preset", "fast", "-b:v", "3000k"]),
            "balanced" => command.args(["-preset", "medium", "-b:v", "6000k"]),
            _ => command.args(["-preset", "slow", "-b:v", "10000k"]),
        },
        "h264_amf" | "hevc_amf" => match hardware_mode {
            "low" => command.args(["-quality", "speed"]),
            _ => command.args(["-quality", "balanced"]),
        },
        "h264_qsv" | "hevc_qsv" => match hardware_mode {
            "low" => command.args(["-preset", "veryfast"]),
            _ => command.args(["-preset", "medium"]),
        },
        "h264_videotoolbox" | "hevc_videotoolbox" => match hardware_mode {
            "low" => command.args(["-b:v", "3000k"]),
            _ => command.args(["-b:v", "6000k"]),
        },
        _ => match hardware_mode {
            "low" => command.args(["-preset", "ultrafast", "-crf", "28"]),
            "balanced" => command.args(["-preset", "veryfast", "-crf", "25"]),
            _ => command.args(["-preset", "fast", "-crf", "23"]),
        },
    };
}
