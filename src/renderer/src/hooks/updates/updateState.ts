export interface ReleaseCheck {
  hasUpdate: boolean
  currentVersion: string
  latestVersion: string | null
  releaseUrl: string | null
  releaseNotes: string | null
  canInstall: boolean
  size: number | null
}

// Dismissal is intentionally in memory only, never localStorage/sessionStorage.
export function visibleUpdate(release: ReleaseCheck | undefined, dismissed: boolean) {
  if (dismissed || !release?.hasUpdate || !release.latestVersion || !release.releaseUrl) return null
  return { version: release.latestVersion, currentVersion: release.currentVersion,
    url: release.releaseUrl, canInstall: release.canInstall === true, size: release.size }
}
