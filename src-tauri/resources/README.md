# Tai nguyen dong goi

- `ffmpeg*`, `ffprobe*`: binary xu ly va doc thong tin media theo nen tang.
- `deno.exe`: runtime cho downloader hien tai tren Windows.
- `voices/`: voice asset cua ung dung; file `.pt` OmniVoice dat tai day neu
  muon dong goi san, README con cua folder mo ta contract phat hien voice.

Ten resource phai phu hop voi wildcard trong `tauri.conf.json`. Khong commit
API key, file nguoi dung hoac binary khong ro nguon.

## English

This folder contains packaged runtime resources: FFmpeg/FFprobe media
binaries, the Windows downloader runtime, and the optional `voices/` library.
Resource names must match the wildcard scope in `tauri.conf.json`. Do not add
API keys, user files, or binaries with an unknown source.
