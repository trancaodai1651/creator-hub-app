# Module Watermark

## Muc dich

Trang nay dong logo/watermark len mot hoac nhieu video dau vao, ho tro chon
mot file, nhieu file hoac ca folder video, xem truoc vung khung hinh, chon
`Fill` hoac `Fit`, va keo logo den vi tri tuy y. Viec ket xuat duoc thuc hien boi `watermark_video` trong
`src-tauri/src/commands/watermark.rs`.

## File va cong nghe

- `WatermarkTab.tsx`: React UI, preview video, khung tỉ le va pointer drag.
- `watermark.types.ts`: union type cho tỉ le, che do va ket qua.
- `watermark.constants.ts`: kich thuoc khung hinh, preset vi tri, ham hien thi.
- `../../hooks/watermark/useWatermark.ts`: React state, batch dialog, invoke va
  theo doi tien trinh.
- `../../../../src-tauri/src/commands/watermark.rs`: Rust/Tauri, validate
  path, chon encoder CPU/GPU va chay FFmpeg filter.

## Luong du lieu

1. Nguoi dung chon mot video, nhieu video hoac folder video va logo bang native dialog.
2. UI doi path local sang asset URL chi de preview; path goc duoc giu cho IPC.
3. Preview ap dung cung ratio, fill/fit, size va toa do ma nguoi dung dang xem.
4. Khi xuat, hook gui tung video theo thu tu cho Rust. Rust tao file moi co tien to
   `WATERMARK_`, tu them hau to neu trung ten va khong ghi de file goc.

## Gioi han

Preview trong dev web khong co native asset protocol se khong doc duoc path
local. Build Tauri la runtime chinh cho dialog va FFmpeg. GPU la lua chon
encoder; neu encoder khong chay, command tu dong lui ve CPU va bao ket qua.

## English

The Watermark module overlays a logo on one or more selected videos, supports
single-file, multi-file, and folder selection, previews every supported ratio,
supports Fill/Fit and pointer drag, and exports through the `watermark_video`
Rust command in a sequential batch. `WatermarkTab.tsx` owns presentation;
`watermark.types.ts` and `watermark.constants.ts` define the contract;
`useWatermark.ts` owns dialogs, preview URLs, progress, codec, resolution, and
GPU/CPU selection. The original file is never overwritten. Tauri is the
runtime that provides native dialogs, asset URLs, and FFmpeg.
