use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use reqwest::header::USER_AGENT;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter};

const RELEASES_URL: &str = "https://api.github.com/repos/trancaodai1651/creator-hub-app/releases/latest";
const RELEASE_PAGE: &str = "https://github.com/trancaodai1651/creator-hub-app/releases/tag";

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    body: Option<String>,
    assets: Vec<GithubAsset>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub has_update: bool,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub release_notes: Option<String>,
    pub download_url: Option<String>,
    pub file_name: Option<String>,
    pub release_url: Option<String>,
}

fn version_parts(version: &str) -> Option<[u64; 3]> {
    let version = version.trim();
    let version = version.strip_prefix('v').unwrap_or(version);
    let mut parts = version.split('.').map(str::parse::<u64>);
    let numeric = [parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?];
    (parts.next().is_none() && format!("{}.{}.{}", numeric[0], numeric[1], numeric[2]) == version)
        .then_some(numeric)
}

fn is_newer_version(latest: &str, current: &str) -> bool {
    match (version_parts(latest), version_parts(current)) {
        (Some(latest), Some(current)) => latest > current,
        (Some(latest), None) => current
            .split_once('-')
            .and_then(|(base, _)| version_parts(base))
            .is_some_and(|base| latest >= base),
        _ => false,
    }
}

fn select_asset(assets: &[GithubAsset]) -> Option<&GithubAsset> {
    #[cfg(target_os = "windows")]
    {
        assets
            .iter()
            .find(|asset| asset.name.to_ascii_lowercase().contains("setup") && asset.name.ends_with(".exe"))
            .or_else(|| assets.iter().find(|asset| asset.name.ends_with(".exe")))
    }

    #[cfg(target_os = "macos")]
    {
        assets.iter().find(|asset| asset.name.ends_with(".dmg"))
    }

    #[cfg(target_os = "linux")]
    {
        assets.iter().find(|asset| asset.name.ends_with(".AppImage"))
    }
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<UpdateInfo, String> {
    let current_version = app.package_info().version.to_string();
    let client = reqwest::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|error| format!("GitHub update check failed: {error}"))?;
    let response = client
        .get(RELEASES_URL)
        .header(USER_AGENT, "Creator-Hub-Updater")
        .send()
        .await
        .map_err(|error| format!("GitHub update check failed: {error}"))?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(UpdateInfo {
            has_update: false,
            current_version,
            latest_version: None,
            release_notes: None,
            download_url: None,
            file_name: None,
            release_url: None,
        });
    }
    let release = response
        .error_for_status()
        .map_err(|error| format!("GitHub update check failed: {error}"))?
        .json::<GithubRelease>()
        .await
        .map_err(|error| format!("Invalid GitHub release response: {error}"))?;

    if version_parts(&release.tag_name).is_none() {
        return Err("GitHub release tags must use vMAJOR.MINOR.PATCH.".into());
    }
    let latest_version = release.tag_name.trim_start_matches('v').to_string();
    let has_update = is_newer_version(&latest_version, &current_version);
    let asset = has_update.then(|| select_asset(&release.assets)).flatten();

    Ok(UpdateInfo {
        has_update,
        current_version,
        latest_version: Some(latest_version),
        release_notes: release.body.filter(|_| has_update),
        download_url: asset.map(|asset| asset.browser_download_url.clone()),
        file_name: asset.map(|asset| asset.name.clone()),
        release_url: Some(format!("{RELEASE_PAGE}/{}", release.tag_name)),
    })
}

fn safe_file_name(file_name: &str) -> Result<String, String> {
    let path = Path::new(file_name);
    let name = path
        .file_name()
        .and_then(|value| value.to_str())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Invalid update file name.".to_string())?;
    Ok(name.to_string())
}

fn emit_progress(app: &AppHandle, message: String, percent: u32) {
    let _ = app.emit("update-progress", json!({ "message": message, "percent": percent }));
}

#[tauri::command]
pub async fn trigger_auto_update(
    app: AppHandle,
    download_url: String,
    file_name: String,
    language: Option<String>,
) -> Result<Value, String> {
    let url = reqwest::Url::parse(&download_url).map_err(|error| format!("Invalid update URL: {error}"))?;
    let host = url.host_str().unwrap_or_default();
    if host != "github.com" && !host.ends_with("githubusercontent.com") {
        return Err("Update downloads must come from GitHub.".to_string());
    }

    let file_name = safe_file_name(&file_name)?;
    let target_path: PathBuf = std::env::temp_dir().join(&file_name);
    let is_vi = language.as_deref() != Some("en");
    let client = reqwest::Client::new();
    let mut response = client
        .get(url)
        .header(USER_AGENT, "Creator-Hub-Updater")
        .send()
        .await
        .map_err(|error| format!("Update download failed: {error}"))?
        .error_for_status()
        .map_err(|error| format!("Update download failed: {error}"))?;

    let total_bytes = response.content_length().unwrap_or(0);
    let mut downloaded_bytes = 0u64;
    let mut file = File::create(&target_path).map_err(|error| format!("Cannot create update file: {error}"))?;
    emit_progress(
        &app,
        if is_vi { "Đang tải bản cập nhật..." } else { "Downloading update..." }.to_string(),
        0,
    );

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("Update download failed: {error}"))?
    {
        file.write_all(&chunk).map_err(|error| format!("Cannot write update file: {error}"))?;
        downloaded_bytes += chunk.len() as u64;
        if total_bytes > 0 {
            let percent = ((downloaded_bytes.saturating_mul(100)) / total_bytes).min(100) as u32;
            emit_progress(
                &app,
                if is_vi {
                    format!("Đang tải bản cập nhật: {percent}%")
                } else {
                    format!("Downloading update: {percent}%")
                },
                percent,
            );
        }
    }
    file.flush().map_err(|error| format!("Cannot finalize update file: {error}"))?;

    #[cfg(target_os = "windows")]
    {
        Command::new(&target_path)
            .spawn()
            .map_err(|error| format!("Cannot launch installer: {error}"))?;
        emit_progress(
            &app,
            if is_vi { "Đã tải xong, đang mở trình cài đặt..." } else { "Download complete, launching installer..." }.to_string(),
            100,
        );
        app.exit(0);
        Ok(json!({ "success": true, "fileName": file_name }))
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = Command::new(&target_path);
        Err("Automatic installation is currently supported on Windows only.".to_string())
    }
}
