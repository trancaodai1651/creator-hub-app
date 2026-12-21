# Creator Hub updates

The update feature runs in both authenticated and signed-out views.
It checks the stable GitHub release at startup (after 2.2 seconds), hourly,
on reconnection, and on demand in Settings. The dialog uses an in-memory
dismissal flag: Skip suppresses reminders until the process is restarted,
or the user explicitly checks again. No preference is persisted.

## Windows automatic installation

The renderer shows the version, installer size and progress. It sends only
the version authorized by the user via the Tauri adapter. Rust re-reads the
official GitHub Releases API, rejects draft/prerelease/downgrade/stale versions,
and selects an exact x64 installer name and repository URL. Existing NSIS
installations (Uninstall.exe next to the executable) use NSIS passive update
and relaunch flags (/P /UPDATE /R); MSI installations use the MSI upgrade with
msiexec /passive /norestart. Windows may request UAC consent. MSI may require
opening the updated application again. No app data deletion flag is used.

Downloads use HTTPS, restricted redirects and a unique app-owned temporary
directory. Size and GitHub's SHA-256 digest are validated before executing.
This is integrity verification against GitHub release metadata, not independent
developer code signing. Missing digests or unsupported platforms present a
manual link instead. Errors keep the dialog open for retry or skip. During
installation startup and media processing, double invocations are prevented
and active media work disables updating.

macOS uses the official release page rather than replacing the installed
application automatically; a signed macOS updater is not configured.

## Tests

Run node --test tests/unit/update-state.node.mjs and
rustc --test tests/unit/updater-policy.rs -o updater-policy-tests.exe
then execute the compiled tests. CI runs these gates before bundling.
