# yt-dlp updates

Tauri starts the updater in the background. It checks the stable yt-dlp
GitHub release at startup and every six hours. A failed check retries in
15 minutes. Downloads are verified against the official SHA-256 manifest
before they are made available in a versioned directory under app-local
data.

Search, metadata and download commands use the newest available executable,
including the bundled sidecar on a fresh or offline install. Running
downloads keep their current executable while the updater stages a new one.
