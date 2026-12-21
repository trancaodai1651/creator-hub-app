use std::fs::{self, OpenOptions};
use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use reqwest::{header::USER_AGENT, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter};

mod policy;
use policy::*;

const RELEASES_URL: &str =
    "https://api.github.com/repos/trancaodai1651/creator-hub-app/releases/latest";
const RELEASE_PAGE: &str = "https://github.com/trancaodai1651/creator-hub-app/releases/tag";
const MAX_INSTALLER_BYTES: u64 = 1024 * 1024 * 1024;
static INSTALLING: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    size: u64,
    digest: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    body: Option<String>,
    assets: Vec<GithubAsset>,
    draft: bool,
    prerelease: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    has_update: bool,
    current_version: String,
    latest_version: Option<String>,
    release_notes: Option<String>,
    release_url: Option<String>,
    can_install: bool,
    size: Option<u64>,
}

async fn latest_release() -> Result<Option<GithubRelease>, String> {
    let client = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(RELEASES_URL)
        .header(USER_AGENT, "Creator-Hub-Updater")
        .send()
        .await
        .map_err(|e| format!("GitHub update check failed: {e}"))?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let release = response
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json::<GithubRelease>()
        .await
        .map_err(|e| e.to_string())?;
    if release.draft
        || release.prerelease
        || version_parts(&release.tag_name).is_none()
        || !release.tag_name.starts_with('v')
    {
        return Err("GitHub did not return a stable vMAJOR.MINOR.PATCH release.".into());
    }
    Ok(Some(release))
}

// Preserve the installation family. Tauri NSIS installs Uninstall.exe alongside
// the app; MSI installations do not. Do not run NSIS over an MSI installation.
fn select_asset(release: &GithubRelease) -> Option<&GithubAsset> {
    #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
    {
        let exe = std::env::current_exe().ok()?;
        let nsis = exe.parent()?.join("Uninstall.exe").is_file();
        let version = release.tag_name.strip_prefix('v')?;
        let name = windows_asset_name(version, nsis);
        release.assets.iter().find(|asset| {
            asset.name == name
                && asset.browser_download_url == official_asset_url(version, &name)
                && asset.size > 0
                && asset.size <= MAX_INSTALLER_BYTES
                && asset.digest.as_deref().and_then(valid_digest).is_some()
        })
    }
    #[cfg(not(all(target_os = "windows", target_arch = "x86_64")))]
    {
        let _ = release;
        None
    }
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) -> Result<UpdateInfo, String> {
    let current_version = app.package_info().version.to_string();
    let Some(release) = latest_release().await? else {
        return Ok(UpdateInfo {
            has_update: false,
            current_version,
            latest_version: None,
            release_notes: None,
            release_url: None,
            can_install: false,
            size: None,
        });
    };
    let latest_version = release.tag_name.trim_start_matches('v').to_string();
    let has_update = is_newer_version(&latest_version, &current_version);
    let asset = has_update.then(|| select_asset(&release)).flatten();
    let can_install = asset.is_some();
    let size = asset.map(|asset| asset.size);
    Ok(UpdateInfo {
        has_update,
        current_version,
        latest_version: Some(latest_version),
        release_notes: release.body.filter(|_| has_update),
        release_url: Some(format!("{RELEASE_PAGE}/{}", release.tag_name)),
        can_install,
        size,
    })
}

fn emit_progress(app: &AppHandle, stage: &str, percent: u32) {
    let _ = app.emit(
        "update-progress",
        json!({ "stage": stage, "percent": percent }),
    );
}

struct InstallGuard;
impl Drop for InstallGuard {
    fn drop(&mut self) {
        INSTALLING.store(false, Ordering::Release);
    }
}

#[tauri::command]
pub async fn trigger_auto_update(
    app: AppHandle,
    expected_version: String,
) -> Result<Value, String> {
    if INSTALLING
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return Err("An update is already in progress.".into());
    }
    let _guard = InstallGuard;
    // Renderer supplies only the version it showed to the user. Fetch the
    // trusted repository again instead of accepting an arbitrary executable URL.
    let release = latest_release()
        .await?
        .ok_or("Release no longer available.")?;
    let version = release.tag_name.trim_start_matches('v');
    if version != expected_version
        || !is_newer_version(version, &app.package_info().version.to_string())
    {
        return Err("The latest version has changed. Check for updates again.".into());
    }
    let asset =
        select_asset(&release).ok_or("No verified automatic installer for this installation.")?;
    let expected_digest = asset
        .digest
        .as_deref()
        .and_then(valid_digest)
        .ok_or("Missing installer digest.")?;
    let client = reqwest::Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(1200))
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let url = attempt.url();
            if attempt.previous().len() < 8
                && url.scheme() == "https"
                && url.host_str().is_some_and(trusted_redirect)
                && url.username().is_empty()
                && url.password().is_none()
                && url.port().is_none()
            {
                attempt.follow()
            } else {
                attempt.error("Untrusted installer redirect")
            }
        }))
        .build()
        .map_err(|e| e.to_string())?;
    let mut response = client
        .get(&asset.browser_download_url)
        .header(USER_AGENT, "Creator-Hub-Updater")
        .send()
        .await
        .map_err(|e| format!("Update download failed: {e}"))?
        .error_for_status()
        .map_err(|e| e.to_string())?;
    if response
        .content_length()
        .is_some_and(|length| length != asset.size)
    {
        return Err("Installer content length does not match GitHub release.".into());
    }
    // A fresh, app-owned directory prevents collisions with old installers.
    let folder = std::env::temp_dir().join(format!(
        "creator-hub-update-{:032x}",
        rand::random::<u128>()
    ));
    fs::create_dir(&folder).map_err(|e| e.to_string())?;
    let target_path = folder.join(&asset.name);
    let result = async {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target_path)
            .map_err(|e| e.to_string())?;
        let mut hasher = Sha256::new();
        let mut received = 0u64;
        let mut last_percent = 0;
        emit_progress(&app, "downloading", 0);
        while let Some(chunk) = response.chunk().await.map_err(|e| e.to_string())? {
            received += chunk.len() as u64;
            if received > asset.size {
                return Err("Installer exceeds expected size.".to_string());
            }
            hasher.update(&chunk);
            file.write_all(&chunk).map_err(|e| e.to_string())?;
            let percent = (received * 100 / asset.size).min(99) as u32;
            if percent != last_percent {
                emit_progress(&app, "downloading", percent);
                last_percent = percent;
            }
        }
        emit_progress(&app, "verifying", 99);
        if received != asset.size
            || !format!("{:x}", hasher.finalize()).eq_ignore_ascii_case(expected_digest)
        {
            return Err("Installer size or SHA-256 verification failed.".to_string());
        }
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        #[cfg(target_os = "windows")]
        {
            use std::process::Command;
            if asset.name.ends_with(".msi") {
                let windows = std::env::var_os("SystemRoot")
                    .ok_or("Windows system directory unavailable.")?;
                Command::new(
                    std::path::PathBuf::from(windows)
                        .join("System32")
                        .join("msiexec.exe"),
                )
                .arg("/i")
                .arg(&target_path)
                .args(["/passive", "/norestart"])
                .spawn()
                .map_err(|e| format!("Cannot launch MSI installer: {e}"))?;
            } else {
                Command::new(&target_path)
                    .args(["/P", "/UPDATE", "/R"])
                    .spawn()
                    .map_err(|e| format!("Cannot launch installer: {e}"))?;
            }
            emit_progress(&app, "installing", 100);
            app.exit(0);
            Ok(json!({ "success": true }))
        }
        #[cfg(not(target_os = "windows"))]
        {
            Err("Automatic installation is currently supported on Windows only.".to_string())
        }
    }
    .await;
    if result.is_err() {
        // Only remove the single file and directory created by this attempt.
        let _ = fs::remove_file(&target_path);
        let _ = fs::remove_dir(&folder);
    }
    result
}
