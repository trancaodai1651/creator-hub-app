# Huong dan cho `src`

`src` chua hai runtime frontend: React renderer va Electron main/preload legacy.
Khi sua UI Tauri, uu tien `src/renderer/src`; chi sua `src/main` neu luong
Electron tuong ung van duoc su dung.

## Ranh gioi

- `renderer/src/modules`: component man hinh, khong truc tiep chay lenh he thong.
- `renderer/src/hooks`: state va goi adapter.
- `renderer/src/services`: request mang va xu ly du lieu ben ngoai.
- `renderer/src/utils`: cau noi runtime va session.
- `main/ipc`: IPC Electron cu; khong dung thay cho Tauri command moi.

Doc README cua folder truoc khi sua module do.

## English

`src` contains the frontend runtime and the legacy Electron main/preload
runtime. For Tauri UI work, prefer `src/renderer/src`; touch Electron code
only when the related legacy path is still used. Renderer modules own
presentation, hooks own state and adapter calls, services own external
requests, and utils own runtime/session boundaries. Read the nearest README
before changing a module.
