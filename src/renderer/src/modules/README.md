# Cac man hinh tinh nang

Moi file hoac folder o day la mot tab cua Creator Hub. Tab chi nen chiu trach
nhiem hien thi va dieu phoi thao tac nguoi dung; state, dialog va IPC nam trong
hook tuong ung. Cac tinh nang moi co nhieu file duoc dat trong folder rieng.

## Cac tab chinh

- `JoinerTab.tsx`: giao dien gop video va cau hinh ban dai/ngan.
- `HighlightTab.tsx`: giao dien tu dong phan tich va cat highlight.
- `CleanerTab.tsx`: quet cache an toan va canh bao phan mem dang ngo.
- `watermark/`: trang dong dau watermark doc lap, co preview va keo-tha.

## Them tab moi

Khong dua logic FFmpeg vao component. Tao `hooks/<feature>/`, command Rust
tuong ung, README cua feature, sau do noi tab vao `App.tsx` va navigation.

## English

This folder contains feature screens. Tabs should present UI and coordinate
user actions only; state, dialogs, and IPC belong in the corresponding hook.
Joiner handles long/short video composition, Highlight handles analysis and
cutting, Cleaner handles allowlisted cache checks, and Watermark is an
independent preview-and-export workspace. Keep FFmpeg out of React components
and document every multi-file feature in its own README.
