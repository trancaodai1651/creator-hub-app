# Highlight analysis (Creator Hub 2.0.13)

The analysis feature lives in `useHighlightAnalysis.ts` (renderer state, validated
selection and progress), `types.ts` (IPC contract) and
`modules/highlight/HighlightAnalysisPanel.tsx` (source reports, per-second
timeline, editable timestamps and local preview). `useJoiner.ts` retains the
existing export settings and invokes the native export command. All commands
and events use the Tauri adapter.

## Native pipeline

- `src-tauri/src/commands/highlight/media_scan.rs` probes the video and streams
  FFmpeg metadata for **every decoded presentation frame**, at an analysis
  resolution of up to 640 px on each side; it measures luma difference, peaks,
  scene changes, dark and nearly unchanged frames. Actual PTS, not nominal
  frame numbers, drive the timeline; no FPS subsampling is used for this scan.
- First audio track is analyzed in 250 ms RMS windows and mapped to seconds.
  Each second aggregates frame count, motion, scene changes, audio activity,
  darkness and optional speech coverage. Scans are bounded to 24-hour sources.
- `timeline.rs` scores overlapping windows across the entire timeline, selects
  non-overlapping candidates, honors the chosen time range (allowing only
  frame-level rounding or a source shorter than minimum), favors nearby scene,
  quiet and sentence/word boundaries, and snaps to actual frame PTS. No
  arbitrary first-minute fallback when signals are insufficient. The score is
  a heuristic, not proof that an audience will find a clip compelling.
- Optional explicit consent for Groq Whisper sends 5-minute overlapping audio
  chunks and uses timestamped sentences and words. Optional Gemini semantic
  review sends JPEG samples of the shortlisted clips, one sample per second
  up to approximately 90 samples per candidate. These APIs can consume quota;
  the app does not upload audio or images unless the user opts in. The AI
  review supplies a score/summary and never fabricates cut timestamps. When
  unavailable, local analysis remains usable and the UI reports its status.
- Output intervals are validated against the original source duration. Accurate
  FFmpeg seeking, re-encoding and microsecond arguments select frames rather
  than copying from a preceding keyframe. No silent shortening for short-video
  limits or audio ending early. Multi-clip exports normalize canvas, FPS,
  encoder and audio stream format; single cuts keep presentation timing.
  Video preview depends on WebView codec support; local FFmpeg export does not.

## Verification

`node --test tests/unit/highlight-state.node.mjs` covers UI state/limits. The
Rust timeline tests exercise VFR timestamps, quiet/black footage, later action,
short sources and non-overlapping cuts. Set `HIGHLIGHT_FFMPEG` and
`HIGHLIGHT_FFPROBE` to the bundled binaries then run
`rustc --edition 2021 --test tests/unit/highlight-timeline.rs -o highlight-tests.exe`
and execute it. The synthetic video smoke test checks all 400 frames and that
a non-keyframe cut produces exactly 79 frames at 25 FPS.
