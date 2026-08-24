# Hook Watermark

`useWatermark.ts` la state machine nho cho trang Watermark. Hook khong render
JSX; no quan ly path video/logo, ratio, fill/fit, toa do keo-tha, CPU/GPU,
thu muc luu, progress va goi command `watermark-video`.

Mọi path duoc gui cho Tauri chi sau khi nguoi dung chon qua dialog. Component
khong tu y quet thu muc hay doc file ngoai y muon.

## English

`useWatermark.ts` is the state machine for video/logo paths, original and
custom ratios, Fill/Fit, drag coordinates, output folder, H.264/H.265,
4K/1080P/original resolution, hardware selection, progress, and the
`watermark-video` command. It does not render JSX, scan directories, or access
files outside paths explicitly selected through a native dialog.
