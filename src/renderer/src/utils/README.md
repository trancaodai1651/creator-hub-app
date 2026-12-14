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

Desktop builds use local accounts and activity by default. Set
`VITE_HUB_API_URL` in `.env.local` for development or as a GitHub Actions
repository variable for released builds that should use a remote account
server. Server and local sessions are specific to their account stores.
On a new device, create the local administrator from the sign-in screen,
then create access codes in the admin panel. For a new server data store,
set `HUB_ADMIN_USERNAME` and `HUB_ADMIN_PASSWORD` in the server environment
before startup. Existing stored accounts and access codes remain available.
