# Tien ich runtime

- `tauriAdapter.ts`: mot API invoke/on cho Tauri va Electron.
- `accountService.ts`: session, quyen va activity tracking.

Module UI khong goi truc tiep `@tauri-apps/api` neu chi can invoke. Neu can
preview tai nguyen local, dung `convertFileSrc` tai feature va co fallback cho
web preview.
