use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;

use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Manager};
use tauri_plugin_shell::{process::Command, ShellExt};

const RELEASE_API: &str = "https://api.github.com/repos/yt-dlp/yt-dlp/releases/latest";
const RELEASE_DOWNLOADS: &str = "https://github.com/yt-dlp/yt-dlp/releases/download";
const CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const RETRY_INTERVAL: Duration = Duration::from_secs(15 * 60);
const MAX_BINARY_BYTES: u64 = 100 * 1024 * 1024;
type Version = (i32, u32, u32);

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

fn asset_name() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("yt-dlp.exe"),
        ("windows", "aarch64") => Some("yt-dlp_arm64.exe"),
        ("macos", _) => Some("yt-dlp_macos"),
        _ => None,
    }
}

fn version(tag: &str) -> Option<Version> {
    if tag.len() != 10
        || !tag
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'.')
    {
        return None;
    }
    let mut parts = tag.split('.');
    let year = parts.next()?.parse().ok()?;
    let month = parts.next()?.parse().ok()?;
    let day = parts.next()?.parse().ok()?;
    if format!("{year:04}.{month:02}.{day:02}") != tag {
        return None;
    }
    chrono::NaiveDate::from_ymd_opt(year, month, day)?;
    Some((year, month, day))
}

fn cached_binary(root: &Path, asset: &str) -> Option<PathBuf> {
    fs::read_dir(root)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let tag = version(entry.file_name().to_str()?)?;
            let binary = entry.path().join(asset);
            binary.is_file().then_some((tag, binary))
        })
        .max_by_key(|(tag, _)| *tag)
        .map(|(_, binary)| binary)
}

struct Engine {
    root: PathBuf,
    asset: &'static str,
    bundled_tag: std::sync::OnceLock<Option<Version>>,
}

impl Engine {
    fn current(&self) -> Option<PathBuf> {
        let binary = cached_binary(&self.root, self.asset)?;
        let cached = version(binary.parent()?.file_name()?.to_str()?)?;
        if self
            .bundled_tag
            .get()
            .and_then(|tag| *tag)
            .is_some_and(|tag| tag >= cached)
        {
            return None;
        }
        Some(binary)
    }
}

pub fn command(app: &AppHandle) -> Result<Command, String> {
    if let Some(binary) = app
        .try_state::<Engine>()
        .and_then(|engine| engine.current())
    {
        return Ok(app.shell().command(binary));
    }
    app.shell()
        .sidecar("yt-dlp")
        .map_err(|error| error.to_string())
}

pub fn start_updates(app: AppHandle) {
    let (Some(asset), Ok(root)) = (asset_name(), app.path().app_local_data_dir()) else {
        return;
    };
    app.manage(Engine {
        root: root.join("yt-dlp"),
        asset,
        bundled_tag: std::sync::OnceLock::new(),
    });
    tauri::async_runtime::spawn(async move {
        let engine = app.state::<Engine>();
        let bundled_version = match app.shell().sidecar("yt-dlp") {
            Ok(command) => tokio::time::timeout(
                Duration::from_secs(10),
                command.args(["--ignore-config", "--version"]).output(),
            )
            .await
            .ok()
            .and_then(Result::ok)
            .filter(|output| output.status.success())
            .and_then(|output| version(String::from_utf8_lossy(&output.stdout).trim())),
            Err(_) => None,
        };
        let _ = engine.bundled_tag.set(bundled_version);

        let Ok(client) = Client::builder()
            .user_agent("Creator-Hub-yt-dlp")
            .https_only(true)
            .connect_timeout(Duration::from_secs(8))
            .timeout(Duration::from_secs(120))
            .build()
        else {
            return;
        };
        loop {
            let wait = match update(&client, &engine).await {
                Ok(()) => CHECK_INTERVAL,
                Err(error) => {
                    eprintln!("yt-dlp update: {error}");
                    RETRY_INTERVAL
                }
            };
            tokio::time::sleep(wait).await;
        }
    });
}

fn checksum_for(manifest: &str, asset: &str) -> Option<String> {
    manifest.lines().find_map(|line| {
        let (hash, name) = line.split_once(char::is_whitespace)?;
        let name = name.trim_start().trim_start_matches('*');
        (name == asset && hash.len() == 64 && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| hash.to_ascii_lowercase())
    })
}

async fn update(client: &Client, engine: &Engine) -> Result<(), String> {
    let release = client
        .get(RELEASE_API)
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .json::<Release>()
        .await
        .map_err(|error| error.to_string())?;
    let latest = version(&release.tag_name).ok_or("Unrecognized stable yt-dlp version.")?;
    let cached = engine
        .current()
        .and_then(|binary| version(binary.parent()?.file_name()?.to_str()?));
    let bundled = engine.bundled_tag.get().and_then(|tag| *tag);
    if cached.max(bundled).is_some_and(|current| current >= latest) {
        return Ok(());
    }

    let release_url = format!("{RELEASE_DOWNLOADS}/{}", release.tag_name);
    let manifest = client
        .get(format!("{release_url}/SHA2-256SUMS"))
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?
        .text()
        .await
        .map_err(|error| error.to_string())?;
    let expected =
        checksum_for(&manifest, engine.asset).ok_or("Missing official SHA-256 checksum.")?;
    let directory = engine.root.join(&release.tag_name);
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let target = directory.join(engine.asset);
    let staged = directory.join(format!("download-{:016x}.tmp", rand::random::<u64>()));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&staged)
        .map_err(|error| error.to_string())?;
    let result = download(client, &release_url, engine.asset, &expected, file)
        .await
        .and_then(|()| fs::rename(&staged, &target).map_err(|error| error.to_string()));
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

async fn download(
    client: &Client,
    release_url: &str,
    asset: &str,
    expected: &str,
    mut file: File,
) -> Result<(), String> {
    let mut response = client
        .get(format!("{release_url}/{asset}"))
        .send()
        .await
        .map_err(|error| error.to_string())?
        .error_for_status()
        .map_err(|error| error.to_string())?;
    let mut hash = Sha256::new();
    let mut size = 0;
    while let Some(bytes) = response.chunk().await.map_err(|error| error.to_string())? {
        size += bytes.len() as u64;
        if size > MAX_BINARY_BYTES {
            return Err("yt-dlp download exceeds its size limit.".into());
        }
        file.write_all(&bytes).map_err(|error| error.to_string())?;
        hash.update(&bytes);
    }
    if size == 0 || format!("{:x}", hash.finalize()) != expected {
        return Err("yt-dlp download failed SHA-256 verification.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o755))
            .map_err(|error| error.to_string())?;
    }
    file.sync_all().map_err(|error| error.to_string())
}
