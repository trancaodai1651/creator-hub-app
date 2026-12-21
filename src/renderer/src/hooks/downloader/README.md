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
- `commands/downloader.rs` dispatches the existing `get_video_info` and
  `download_video` commands. `commands/downloader/collection.rs` normalizes
  channel/playlist URLs, flattens yt-dlp metadata, resolves nested tab
  references and filters unavailable, duplicate and current/upcoming videos.

The metadata response adds `playlistName`, `isYouTubeCollection`, `entries`,
`duplicates`, `skipped` and `incomplete`. Each entry also carries
`videoKind` (`regular`, `shorts` or `unknown`). Classification uses the
extractor's actual Shorts URLs and channel-tab information, not duration.
Unknown entries are included in the All videos scope only and counted
separately. Each entry uses an individual video URL and
downloads with the existing yt-dlp/FFmpeg pipeline. No new native command or
runtime dependency is required. Flat metadata avoids a full video extraction
for each item during discovery; each task uses best quality by default.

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
npx tsc --noEmit -p tsconfig.web.json
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
```
