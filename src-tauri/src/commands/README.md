# Tauri commands

Moi file la mot boundary he thong cho mot nhom chuc nang. `joiner.rs` va
`highlight.rs` xu ly pipeline gop/cat; `cleaner.rs` chi quet va dọn cac vung
cache trong allowlist; `watermark.rs` xu ly dong watermark voi FFmpeg.
`media_export.rs` la module dung chung cho H.264/H.265, 4K/1080P/goc va danh
sach encoder GPU/CPU cua moi pipeline.

## Convention

- Ten Rust dung snake_case; renderer goi ten kebab-case qua adapter.
- Command khong duoc tin vao tham so UI: phai validate file, ratio, encoder va
  output directory.
- Neu GPU khong co encoder phu hop, fallback theo codec (`libx264` hoac
  `libx265`) va tra ve ket qua ro rang.
- Loi FFmpeg can giu stderr ngan gon de hien thi trong modal.
