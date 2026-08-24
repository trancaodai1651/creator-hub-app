# Creator Hub Agent Guide

## Muc dich

Creator Hub la ung dung Tauri + React + TypeScript cho quy trinh video, voi
mot so IPC legacy cua Electron. Tai lieu nay la diem vao ngan cho agent khi
fix loi: doc dung folder cua tinh nang truoc, chi mo file lien quan, va chay
gate phu hop thay vi doc toan bo repo.

## Ban do nhanh

- `src/renderer/src/modules/`: man hinh va UI theo tinh nang.
- `src/renderer/src/hooks/`: state, dialog, invoke va event listener cua UI.
- `src/renderer/src/services/`: API dich vu nhu Gemini, khong chua UI.
- `src/renderer/src/utils/`: adapter Tauri/Electron, tai khoan va theo doi.
- `src/renderer/src/constants/`: navigation, theme va tu dien ngon ngu.
- `src-tauri/src/commands/`: lenh Rust Tauri va pipeline FFmpeg.
- `src-tauri/resources/`: binary va tai nguyen duoc dong goi cung ung dung.
- `server/`: dich vu phu tro khi chay Electron/legacy.

## Quy tac fix loi

1. Bat dau bang `rg` tai folder cua tinh nang va xem `README.md` gan nhat.
2. UI chi goi IPC qua `src/renderer/src/utils/tauriAdapter.ts`.
3. Command moi phai duoc khai bao trong `commands/mod.rs` va `main.rs`.
4. Khong xoa cache, file he thong, access code hay tai nguyen nguoi dung khi
   chua co allowlist va xac nhan ro rang.
5. Tieng Viet la ngon ngu mac dinh. Neu them chuoi giao dien, cap nhat ca
   `constants/locales/vi.ts` va `en.ts`, hoac ghi ro neu la noi dung ky thuat.
6. Khong dua secret vao git. API key chi doc tu state/localStorage/env.

## Cac lenh kiem tra

```powershell
npx tsc --noEmit -p tsconfig.web.json
npm run build
cargo check --manifest-path src-tauri/Cargo.toml
npm run build:tauri
git diff --check
```

## Quy uoc module

Tinh nang moi nen co mot folder rieng neu co tu hai lop tro len: `types`/
`constants`, hook, UI va command. Moi folder feature phai co `README.md` mo ta
ranh gioi, luong du lieu, API va cac file con. Xem
`src/renderer/src/modules/watermark/` lam mau.

## Pham vi phat hanh

Build Tauri tren Windows tao NSIS/MSI. Build macOS phai chay tren may macOS
tuong ung de xac nhan Intel hoac Apple Silicon; khong coi build Windows la
bang chung cho binary macOS.
