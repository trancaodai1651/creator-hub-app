pub(super) fn version_parts(version: &str) -> Option<[u64; 3]> {
    let version = version.trim();
    let version = version.strip_prefix('v').unwrap_or(version);
    let mut parts = version.split('.').map(str::parse::<u64>);
    let numeric = [
        parts.next()?.ok()?,
        parts.next()?.ok()?,
        parts.next()?.ok()?,
    ];
    (parts.next().is_none() && format!("{}.{}.{}", numeric[0], numeric[1], numeric[2]) == version)
        .then_some(numeric)
}

pub(super) fn is_newer_version(latest: &str, current: &str) -> bool {
    match (version_parts(latest), version_parts(current)) {
        (Some(latest), Some(current)) => latest > current,
        (Some(latest), None) => current
            .split_once('-')
            .and_then(|(base, _)| version_parts(base))
            .is_some_and(|base| latest >= base),
        _ => false,
    }
}

pub(super) fn official_asset_url(version: &str, name: &str) -> String {
    format!("https://github.com/trancaodai1651/creator-hub-app/releases/download/v{version}/{name}")
}

pub(super) fn windows_asset_name(version: &str, nsis: bool) -> String {
    if nsis {
        format!("Creator.Hub_{version}_x64-setup.exe")
    } else {
        format!("Creator.Hub_{version}_x64_en-US.msi")
    }
}

pub(super) fn valid_digest(digest: &str) -> Option<&str> {
    let hex = digest.strip_prefix("sha256:")?;
    (hex.len() == 64 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(hex)
}

pub(super) fn trusted_redirect(host: &str) -> bool {
    host == "github.com"
        || host == "githubusercontent.com"
        || host.ends_with(".githubusercontent.com")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_versions_only_and_no_downgrade() {
        assert!(is_newer_version("v2.0.12", "2.0.11"));
        assert!(is_newer_version("2.10.0", "2.9.9"));
        assert!(!is_newer_version("2.0.11", "2.0.11"));
        assert!(!is_newer_version("2.0.10", "2.0.11"));
        assert!(!is_newer_version("2.1.0-rc.1", "2.0.11"));
    }
    #[test]
    fn exact_assets_and_repo() {
        assert_eq!(
            windows_asset_name("2.0.12", true),
            "Creator.Hub_2.0.12_x64-setup.exe"
        );
        assert_eq!(
            windows_asset_name("2.0.12", false),
            "Creator.Hub_2.0.12_x64_en-US.msi"
        );
        assert_eq!(official_asset_url("2.0.12", "Creator.Hub_2.0.12_x64-setup.exe"), "https://github.com/trancaodai1651/creator-hub-app/releases/download/v2.0.12/Creator.Hub_2.0.12_x64-setup.exe");
    }
    #[test]
    fn digest_and_redirect_validation() {
        assert!(valid_digest(&format!("sha256:{}", "a".repeat(64))).is_some());
        assert!(valid_digest("sha256:invalid").is_none());
        assert!(trusted_redirect("release-assets.githubusercontent.com"));
        assert!(!trusted_redirect("evilgithubusercontent.com"));
        assert!(!trusted_redirect("github.com.evil.example"));
    }
}
