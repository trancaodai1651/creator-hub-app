# Creator Hub Agent Guide / Huong dan Agent Creator Hub

## English

Creator Hub is a Tauri 2 desktop application with a React, TypeScript, and
Rust media pipeline. Use this file as the short entry point when fixing bugs:
inspect the feature folder and nearest README first, then run only the gates
that cover the changed boundary.

### Repository map

- `src/renderer/src/modules/`: feature screens and UI components.
- `src/renderer/src/hooks/`: feature state, dialogs, IPC calls, and listeners.
- `src/renderer/src/services/`: service clients such as Gemini; no UI.
- `src/renderer/src/utils/`: Tauri/Electron adapters, accounts, and tracking.
- `src/renderer/src/constants/`: navigation, theme, locales, and export types.
- `src-tauri/src/commands/`: Rust commands and FFmpeg pipelines.
- `src-tauri/resources/`: bundled binaries and voice assets.
- `server/`: legacy Electron/support services.

### Fix rules

1. Start with `rg` in the feature folder and read its nearest `README.md`.
2. Renderer code must call native IPC through `tauriAdapter.ts`.
3. Register every new Rust command in `commands/mod.rs` and `main.rs`.
4. Never delete system files, cache, access codes, or user resources without
   an explicit allowlist and confirmation.
5. Vietnamese is the default UI language. New UI copy must be added to both
   `constants/locales/vi.ts` and `en.ts`, unless it is an intentionally shared
   technical name.
6. Never commit secrets. Read API keys only from local state or environment.

### Quality gates

```powershell
npx tsc --noEmit -p tsconfig.web.json
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
npm run build:tauri
git diff --check
```

### Module and release rules

Features with two or more layers should have their own folder containing a
README that documents boundaries, data flow, APIs, files, and technologies.
Windows Tauri builds produce MSI/NSIS installers. macOS builds must run on a
macOS runner or Mac to validate Intel, Apple Silicon, or universal output.

## Tiếng Việt

Creator Hub là ứng dụng desktop Tauri 2, dùng React, TypeScript và pipeline
xử lý media bằng Rust. Đây là điểm vào ngắn khi sửa lỗi: đọc folder tính năng
và README gần nhất trước, sau đó chỉ chạy các gate liên quan đến phần đã sửa.

### Bản đồ repository

- `src/renderer/src/modules/`: màn hình và UI theo tính năng.
- `src/renderer/src/hooks/`: state, dialog, IPC và event listener.
- `src/renderer/src/services/`: client dịch vụ như Gemini, không chứa UI.
- `src/renderer/src/utils/`: adapter Tauri/Electron, tài khoản và theo dõi.
- `src/renderer/src/constants/`: navigation, theme, locale và kiểu export.
- `src-tauri/src/commands/`: command Rust và pipeline FFmpeg.
- `src-tauri/resources/`: binary và voice được đóng gói.
- `server/`: dịch vụ legacy Electron/phụ trợ.

### Quy tắc sửa lỗi

1. Bắt đầu bằng `rg` trong folder tính năng và đọc `README.md` gần nhất.
2. Renderer chỉ gọi IPC qua `tauriAdapter.ts`.
3. Command Rust mới phải khai báo trong `commands/mod.rs` và `main.rs`.
4. Không xóa file hệ thống, cache, access code hoặc tài nguyên người dùng khi
   chưa có allowlist và xác nhận rõ ràng.
5. Tiếng Việt là ngôn ngữ mặc định. Chuỗi UI mới phải cập nhật cả
   `constants/locales/vi.ts` và `en.ts`, trừ tên kỹ thuật dùng chung.
6. Không commit secret. Chỉ đọc API key từ state cục bộ hoặc biến môi trường.

### Quy tắc module và phát hành

Tính năng có từ hai lớp trở lên nên có folder riêng và README mô tả ranh giới,
luồng dữ liệu, API, file và công nghệ. Build Tauri trên Windows tạo MSI/NSIS;
build macOS phải chạy trên máy hoặc runner macOS để xác nhận Intel, Apple
Silicon hoặc bản universal.
