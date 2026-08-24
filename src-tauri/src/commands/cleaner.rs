use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from).or_else(|| std::env::var_os("USERPROFILE").map(PathBuf::from))
}

fn folder_size(path: &Path) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else { return 0; };
    if metadata.file_type().is_symlink() { return 0; }
    if metadata.is_file() { return metadata.len(); }
    fs::read_dir(path).ok().into_iter().flatten().filter_map(Result::ok).map(|entry| folder_size(&entry.path())).sum()
}

fn platform_name() -> &'static str {
    if cfg!(target_os = "windows") { "Windows" } else if cfg!(target_os = "macos") { "macOS" } else { "Linux" }
}

fn push_cleanup_item(items: &mut Vec<Value>, id: &str, name: &str, description: &str, path: PathBuf, category: &str) {
    if !path.is_dir() { return; }
    if items.iter().any(|item| {
        let Some(existing) = item["path"].as_str() else { return false; };
        let existing_path = Path::new(existing);
        path == existing_path || path.starts_with(existing_path)
    }) { return; }
    let size = folder_size(&path);
    if size == 0 { return; }
    items.push(json!({
        "id": id,
        "name": name,
        "desc": description,
        "size": size,
        "path": path.to_string_lossy(),
        "category": category,
        "platform": platform_name(),
        "risk": "thấp",
        "safeToClean": true,
        "requiresConfirmation": true
    }));
}

fn scan_nested_cache_dirs(root: &Path, depth: u8, items: &mut Vec<Value>) {
    if depth > 4 || items.len() >= 80 { return; }
    let Ok(entries) = fs::read_dir(root) else { return; };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = fs::symlink_metadata(&path) else { continue; };
        if !metadata.is_dir() || metadata.file_type().is_symlink() { continue; }
        let name = path.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        if ["cache", "caches", "code cache", "gpucache", "cache_data", "thumbnails", "crashdumps"].iter().any(|marker| name == *marker) {
            push_cleanup_item(items, &format!("app-cache-{}", items.len() + 1), "Bộ nhớ đệm ứng dụng", "Cache được phát hiện trong thư mục dữ liệu của một phần mềm.", path, "Cache phần mềm");
            continue;
        }
        if !["packages", "windowsapps", "system32", "node_modules"].iter().any(|blocked| name == *blocked) {
            scan_nested_cache_dirs(&path, depth + 1, items);
        }
        if items.len() >= 80 { break; }
    }
}

fn collect_cleanup_items() -> Vec<Value> {
    let mut items = Vec::new();
    push_cleanup_item(&mut items, "user-temp", "Tệp tạm của người dùng", "Tệp tạm được ứng dụng tạo trong phiên làm việc.", std::env::temp_dir(), "Tệp tạm");
    let Some(home) = home_dir() else { return items; };

    if cfg!(target_os = "windows") {
        if let Some(local_app_data) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
            push_cleanup_item(&mut items, "windows-d3d-cache", "Bộ nhớ đệm đồ họa DirectX", "Bộ nhớ đệm shader có thể tạo lại khi cần.", local_app_data.join("D3DSCache"), "Bộ nhớ đệm hệ thống");
            push_cleanup_item(&mut items, "windows-crash-dumps", "Báo cáo sự cố ứng dụng", "Tệp dump dùng cho chẩn đoán sự cố, có thể xóa sau khi đã gửi báo cáo.", local_app_data.join("CrashDumps"), "Báo cáo sự cố");
            push_cleanup_item(&mut items, "chrome-cache", "Bộ nhớ đệm Google Chrome", "Cache trình duyệt trong hồ sơ người dùng hiện tại.", local_app_data.join("Google/Chrome/User Data/Default/Cache/Cache_Data"), "Trình duyệt");
            push_cleanup_item(&mut items, "edge-cache", "Bộ nhớ đệm Microsoft Edge", "Cache trình duyệt trong hồ sơ người dùng hiện tại.", local_app_data.join("Microsoft/Edge/User Data/Default/Cache/Cache_Data"), "Trình duyệt");
            push_cleanup_item(&mut items, "capcut-cache", "Bộ nhớ đệm CapCut", "Cache dựng và xem trước của CapCut, không xóa video dự án.", local_app_data.join("CapCut/User Data/Cache"), "Ứng dụng sáng tạo");
            scan_nested_cache_dirs(&local_app_data, 0, &mut items);
        }
        if let Some(roaming) = std::env::var_os("APPDATA").map(PathBuf::from) {
            push_cleanup_item(&mut items, "windows-recent", "Lối tắt tệp gần đây", "Chỉ xóa danh sách lối tắt, không xóa tệp gốc.", roaming.join("Microsoft/Windows/Recent"), "Lịch sử người dùng");
            scan_nested_cache_dirs(&roaming, 0, &mut items);
        }
    } else if cfg!(target_os = "macos") {
        let library = home.join("Library");
        push_cleanup_item(&mut items, "macos-user-cache", "Bộ nhớ đệm người dùng macOS", "Cache của ứng dụng trong thư mục Library của tài khoản hiện tại.", library.join("Caches"), "Bộ nhớ đệm hệ thống");
        push_cleanup_item(&mut items, "macos-user-logs", "Nhật ký ứng dụng macOS", "Nhật ký cũ của ứng dụng, không xóa dữ liệu dự án.", library.join("Logs"), "Nhật ký");
        push_cleanup_item(&mut items, "macos-xcode-derived", "Xcode DerivedData", "Dữ liệu build tạm có thể tạo lại khi biên dịch.", library.join("Developer/Xcode/DerivedData"), "Công cụ phát triển");
        push_cleanup_item(&mut items, "macos-capcut-cache", "Bộ nhớ đệm CapCut", "Cache dựng và xem trước của CapCut.", library.join("Application Support/CapCut/Cache"), "Ứng dụng sáng tạo");
    } else {
        push_cleanup_item(&mut items, "linux-user-cache", "Bộ nhớ đệm người dùng Linux", "Cache của ứng dụng trong tài khoản hiện tại.", home.join(".cache"), "Bộ nhớ đệm hệ thống");
        push_cleanup_item(&mut items, "linux-user-trash", "Thùng rác người dùng", "Các tệp đã đưa vào thùng rác của tài khoản hiện tại.", home.join(".local/share/Trash/files"), "Thùng rác");
    }
    items
}

fn run_hidden(command: &str, args: &[&str]) -> Option<String> {
    let mut process = Command::new(command);
    #[cfg(target_os = "windows")]
    process.creation_flags(0x08000000);
    let output = process.args(args).output().ok()?;
    if !output.status.success() { return None; }
    Some(String::from_utf8_lossy(&output.stdout).to_string())
}

fn suspicious_keyword(name: &str) -> bool {
    let value = name.to_lowercase();
    ["keygen", "crack", "activator", "patch", "miner", "hacktool", "torrent", "stealer", "injector"].iter().any(|keyword| value.contains(keyword))
}

fn collect_windows_software() -> Vec<Value> {
    let script = "Get-ItemProperty HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*,HKLM:\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\*,HKLM:\\Software\\Wow6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\* -ErrorAction SilentlyContinue | Where-Object {$_.DisplayName} | Select-Object DisplayName,DisplayVersion,Publisher,InstallLocation | ConvertTo-Json -Compress";
    let Some(raw) = run_hidden("powershell", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script]) else { return Vec::new(); };
    let Ok(value) = serde_json::from_str::<Value>(raw.trim()) else { return Vec::new(); };
    let rows = value.as_array().cloned().unwrap_or_else(|| vec![value]);
    rows.into_iter().filter_map(|row| {
        let name = row["DisplayName"].as_str()?.trim().to_string();
        if name.is_empty() { return None; }
        let publisher = row["Publisher"].as_str().unwrap_or("Chưa xác định").to_string();
        let path = row["InstallLocation"].as_str().unwrap_or_default().to_string();
        let flagged = suspicious_keyword(&name) || publisher == "Chưa xác định";
        Some(json!({ "name": name, "version": row["DisplayVersion"].as_str().unwrap_or(""), "publisher": publisher, "path": path, "risk": if flagged { "cần kiểm tra" } else { "chưa phát hiện" }, "riskReason": if suspicious_keyword(&name) { "Tên phần mềm chứa từ khóa cần xác minh, không phải kết luận độc hại." } else if flagged { "Chưa đọc được nhà phát hành từ hệ thống." } else { "Chưa phát hiện dấu hiệu bất thường từ thông tin cài đặt." } }))
    }).collect()
}

fn collect_macos_software() -> Vec<Value> {
    let mut apps = Vec::new();
    let mut roots = vec![PathBuf::from("/Applications")];
    if let Some(home) = home_dir() { roots.push(home.join("Applications")); }
    for root in roots {
        let Ok(entries) = fs::read_dir(root) else { continue; };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("app") { continue; }
            let name = path.file_stem().unwrap_or_default().to_string_lossy().to_string();
            let signed = run_hidden("codesign", &["--verify", "--deep", "--strict", path.to_string_lossy().as_ref()]).is_some();
            let flagged = suspicious_keyword(&name) || !signed;
            apps.push(json!({ "name": name, "version": "", "publisher": "macOS", "path": path.to_string_lossy(), "risk": if flagged { "cần kiểm tra" } else { "chưa phát hiện" }, "riskReason": if suspicious_keyword(&name) { "Tên phần mềm chứa từ khóa cần xác minh, không phải kết luận độc hại." } else if !signed { "Ứng dụng chưa xác thực được chữ ký mã trong lần quét này." } else { "Chữ ký ứng dụng hợp lệ trong lần quét này." } }));
        }
    }
    apps
}

fn collect_linux_software() -> Vec<Value> {
    let Some(raw) = run_hidden("sh", &["-c", "find /usr/share/applications ~/.local/share/applications -maxdepth 1 -name '*.desktop' 2>/dev/null | sort"]) else { return Vec::new(); };
    raw.lines().filter(|line| !line.trim().is_empty()).map(|line| json!({ "name": Path::new(line).file_stem().unwrap_or_default().to_string_lossy(), "version": "", "publisher": "Linux", "path": line, "risk": "chưa phát hiện", "riskReason": "Chưa phát hiện dấu hiệu bất thường từ danh sách ứng dụng." })).collect()
}

fn collect_software() -> Vec<Value> {
    if cfg!(target_os = "windows") { collect_windows_software() } else if cfg!(target_os = "macos") { collect_macos_software() } else { collect_linux_software() }
}

fn collect_security_warnings(software: &[Value]) -> Vec<Value> {
    let mut warnings = software.iter().enumerate().filter_map(|(index, item)| {
        if item["risk"].as_str() != Some("cần kiểm tra") { return None; }
        Some(json!({ "id": format!("software-{}", index + 1), "name": item["name"], "path": item["path"], "severity": "trung bình", "reason": item["riskReason"], "action": "Không tự xóa. Hãy xác minh nguồn tải, chữ ký số và gỡ bằng trình gỡ cài đặt chính thức." }))
    }).collect::<Vec<_>>();
    let mut startup_paths = Vec::new();
    if cfg!(target_os = "windows") {
        if let Some(roaming) = std::env::var_os("APPDATA").map(PathBuf::from) { startup_paths.push(roaming.join("Microsoft/Windows/Start Menu/Programs/Startup")); }
    } else if cfg!(target_os = "macos") {
        if let Some(home) = home_dir() { startup_paths.push(home.join("Library/LaunchAgents")); }
        startup_paths.push(PathBuf::from("/Library/LaunchAgents"));
        startup_paths.push(PathBuf::from("/Library/LaunchDaemons"));
    }
    for root in startup_paths {
        if let Ok(entries) = fs::read_dir(&root) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    warnings.push(json!({ "id": format!("startup-{}", warnings.len() + 1), "name": "Mục tự khởi động", "path": path.to_string_lossy(), "severity": "cao", "reason": "Tệp được chạy cùng hệ điều hành. Cần kiểm tra nguồn và chữ ký trước khi vô hiệu hóa.", "action": "Không tự xóa hoặc vô hiệu hóa." }));
                }
            }
        }
    }
    warnings
}

#[tauri::command]
pub async fn scan_system_junk() -> Result<Value, String> {
    let items = collect_cleanup_items();
    let software = collect_software();
    let warnings = collect_security_warnings(&software);
    let total_size: u64 = items.iter().map(|item| item["size"].as_u64().unwrap_or(0)).sum();
    Ok(json!({
        "success": true,
        "platform": platform_name(),
        "architecture": std::env::consts::ARCH,
        "items": items,
        "software": software,
        "warnings": warnings,
        "summary": { "totalBytes": total_size, "cleanupItems": items.len(), "softwareCount": software.len(), "warningCount": warnings.len() },
        "message": "Đã quét các vùng cache người dùng và danh sách phần mềm. Cảnh báo bảo mật chỉ là gợi ý kiểm tra, không phải kết luận phần mềm độc hại."
    }))
}

fn is_safe_cleanup_path(path: &Path) -> bool {
    let Ok(canonical) = path.canonicalize() else { return false; };
    let lower = canonical.to_string_lossy().to_lowercase();
    let home = home_dir().map(|value| value.to_string_lossy().to_lowercase());
    let is_user_path = home.as_ref().map(|root| lower.starts_with(root)).unwrap_or(false) || canonical == std::env::temp_dir();
    if !is_user_path || canonical.parent().is_none() { return false; }
    ["temp", "cache", "caches", "crashdumps", "d3dscache", "deriveddata", "logs", "recent", "trash"].iter().any(|marker| lower.contains(marker))
}

fn clear_folder_contents(path: &Path) -> (u64, u64) {
    let mut removed_bytes = 0;
    let mut failed = 0;
    let Ok(entries) = fs::read_dir(path) else { return (0, 1); };
    for entry in entries.flatten() {
        let child = entry.path();
        let size = folder_size(&child);
        let result = if child.is_dir() { fs::remove_dir_all(&child) } else { fs::remove_file(&child) };
        if result.is_ok() { removed_bytes += size; } else { failed += 1; }
    }
    (removed_bytes, failed)
}

#[tauri::command]
pub async fn execute_system_clean(targets: Vec<String>) -> Result<Value, String> {
    if targets.is_empty() { return Ok(json!({ "success": false, "message": "Chưa có vùng dọn dẹp nào được chọn." })); }
    let mut removed_bytes = 0;
    let mut failed = 0;
    let mut skipped = 0;
    for target in targets {
        let path = PathBuf::from(target);
        if !path.is_dir() || !is_safe_cleanup_path(&path) { skipped += 1; continue; }
        let (removed, errors) = clear_folder_contents(&path);
        removed_bytes += removed;
        failed += errors;
    }
    Ok(json!({
        "success": removed_bytes > 0 || (failed == 0 && skipped == 0),
        "removedBytes": removed_bytes,
        "failed": failed,
        "skipped": skipped,
        "message": format!("Đã dọn {}. Bỏ qua {} vùng không an toàn và gặp {} lỗi tệp đang được sử dụng.", format_bytes(removed_bytes), skipped, failed)
    }))
}

fn format_bytes(bytes: u64) -> String {
    if bytes == 0 { return "0 B".to_string(); }
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut index = 0;
    while value >= 1024.0 && index < units.len() - 1 { value /= 1024.0; index += 1; }
    format!("{:.2} {}", value, units[index])
}
