# Tien ich runtime

- `tauriAdapter.ts`: mot API invoke/on cho Tauri va Electron.
- `accountService.ts`: session, quyen va activity tracking.

Module UI khong goi truc tiep `@tauri-apps/api` neu chi can invoke. Neu can
preview tai nguyen local, dung `convertFileSrc` tai feature va co fallback cho
web preview.

## English

`tauriAdapter.ts` is the runtime invoke/listener boundary. `accountService.ts`
owns sessions, permissions, and activity tracking. UI modules should not call
the Tauri API directly when an adapter call is sufficient. Use
`convertFileSrc` for local preview assets and provide a clear no-local-file
state in web preview.
