# Downloading YouTube channels and playlists

## Usage

In the Video Downloader, paste a video, channel or playlist link into the
existing input (or use the clipboard button). Select **All videos**,
**Regular videos** (including saved livestream replays), or **Shorts only**
before importing a YouTube channel or playlist. Click **Import / Search** or
press Enter. A YouTube channel URL, including handle, channel ID, legacy
custom URL or a channel tab, requests all available uploads: regular videos,
Shorts and completed livestreams. A link containing a playlist ID requests
that playlist. The scope applies to the new import, not to items already in
the queue; single-video URLs are unaffected. Select a local output folder
(Downloads by default) and click Start Download to process every pending
item, across all queue pages.

## Boundaries and data flow

- `modules/DownloaderTab.tsx` displays the import status, collection summary,
  scope selector, classification badges, queue statistics and paginated video
  cards (50 per page).
- `hooks/useDownloader.ts` owns the queue, scan and download lifecycle,
  local-folder choice and per-video results. It calls IPC via
  `utils/tauriAdapter.ts` only.
- `hooks/downloader/collectionQueue.ts` deduplicates by YouTube video ID,
  filters by the selected scope, combines imported tasks with the current
  queue, and distinguishes failed scans from retryable failed downloads.
- `commands/downloader.rs` dispatches `get_video_info`, `resolve_youtube_titles`,
  `search_video` and `download_video`. `commands/downloader/collection.rs` normalizes
  channel/playlist URLs, flattens yt-dlp metadata, resolves nested tab
  references and filters unavailable, duplicate and current/upcoming videos.
- `commands/downloader/title_metadata.rs` accepts full per-video extraction
  results keyed by video ID and preserves Unicode in safe final filenames.

The metadata response adds `playlistName`, `isYouTubeCollection`, `entries`,
`duplicates`, `skipped` and `incomplete`. Each entry also carries
`videoKind` (`regular`, `shorts` or `unknown`). Classification uses the
extractor's actual Shorts URLs and channel-tab information, not duration.
Unknown entries are included in the All videos scope only and counted
separately. Each entry uses an individual video URL and
downloads with the existing yt-dlp/FFmpeg pipeline. No new runtime dependency
is required. Each task uses best quality by default.

## Original YouTube titles

Flat channel/playlist/search results may contain translated or stale titles.
The initial YouTube collection scan uses IDs and thumbnails only; the queue
resolves selected videos in batches of at most eight via full individual
extraction, without setting a preferred translation language. While titles
resolve the queue remains visible. Starting downloads stops background
scanning after its current batch, and full download metadata resolves the
remaining titles. A scan failure is shown explicitly with the video ID
instead of a guessed title; the user can retry it. Search and single-video
imports also use full extraction for titles.

The exact resolved Unicode title is used in the UI and final filename (both
Fast and HQ). Only filesystem-invalid characters, reserved names, excessive
length and collisions require filename changes. Temporary YouTube files use
a fixed stem and a temporary info JSON file, removed with the existing
download scratch directory. If no title is obtainable, the filename uses
the stable video ID. YouTube may still expose only fallback/localized
metadata for some restricted videos; the app does not translate or invent a
title. The Tauri CSP allows only the known YouTube thumbnail hosts for remote
YouTube images.

Downloads are sequential, continue after individual failures, and stop
after the current native download when requested. Deduplication is scoped to
the current queue; files already on disk outside that queue are not an archive.
Only accessible/downloadable videos can be imported. Platform restrictions,
network errors and extractor changes can prevent complete discovery; known
partial scans show a warning. Use only videos you have permission to download.

## Checks

```powershell
node --test tests/unit/downloader-queue.node.mjs
cargo test --manifest-path src-tauri/Cargo.toml collection::tests
cargo test --manifest-path src-tauri/Cargo.toml title_metadata::tests
npx tsc --noEmit -p tsconfig.web.json
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```
