# Creator Hub updates

`useAppUpdate.ts` checks GitHub Releases through `tauriAdapter.ts` at startup,
once an hour while the app is open, and when the app comes back online. The
Settings action also checks on demand. `App.tsx` displays the release link and
lets the user dismiss the reminder for the current session.

The Rust command in `src-tauri/src/commands/updater.rs` compares the published
tag with the packaged version. Publish a stable GitHub release tagged
`vMAJOR.MINOR.PATCH` to notify installations that use this check.
