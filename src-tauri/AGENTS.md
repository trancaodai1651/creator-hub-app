# Huong dan cho Tauri

Tauri 2 dung Rust commands lam lop he thong. Moi command nhan input primitive
hoac struct serializable, kiem tra path truoc khi chay process, va tra ve
`Result<Value, String>` theo convention hien tai.

## Them command

1. Tao file `src-tauri/src/commands/<feature>.rs`.
2. Khai bao `pub mod <feature>` trong `commands/mod.rs`.
3. Dang ky ham trong `tauri::generate_handler!` cua `main.rs`.
4. Dung binary bundled neu co, fallback PATH chi khi phu hop dev/macOS.
5. Emit progress neu qua trinh dai; khong mo cua so console tren Windows.

## FFmpeg va file system

Tat ca output can nam trong thu muc nguoi dung chon hoac thu muc input. Khong
ghi de file goc neu khong co xac nhan. Path user-provided phai ton tai dung
loai file va duoc chuan hoa truoc khi truyen vao process.

## English

Tauri 2 uses Rust commands as the system boundary. Each command validates
paths and serializable input before starting a process, returns the existing
`Result<Value, String>` convention, and emits progress for long work. Register
new modules in `commands/mod.rs` and handlers in `main.rs`. Keep generated
files in the chosen output directory and never overwrite source media without
explicit user intent. Use bundled FFmpeg when available and hide Windows
console windows.
