import { useCallback, useEffect, useRef, useState } from 'react'
import { tauriApi } from '../../utils/tauriAdapter'

interface ReleaseCheck {
  hasUpdate: boolean
  currentVersion: string
  latestVersion: string | null
  releaseUrl: string | null
}

const checkInterval = 60 * 60 * 1000

export function useAppUpdate() {
  const [release, setRelease] = useState<ReleaseCheck>()
  const [dismissedVersion, setDismissedVersion] = useState<string | null>(null)
  const pending = useRef<Promise<ReleaseCheck> | undefined>(undefined)

  const check = useCallback(async (manual = false) => {
    if (!pending.current) {
      pending.current = tauriApi.invoke<ReleaseCheck | undefined>('check-for-updates')
        .then(result => {
          if (!result) throw new Error('The desktop update service is unavailable.')
          setRelease(result)
          return result
        })
        .finally(() => { pending.current = undefined })
    }
    const result = await pending.current
    if (manual && result.hasUpdate) setDismissedVersion(null)
    return result
  }, [])

  useEffect(() => {
    const checkQuietly = () => { void check().catch(() => {}) }
    const startup = window.setTimeout(checkQuietly, 2200)
    const periodic = window.setInterval(checkQuietly, checkInterval)
    window.addEventListener('online', checkQuietly)
    return () => {
      window.clearTimeout(startup)
      window.clearInterval(periodic)
      window.removeEventListener('online', checkQuietly)
    }
  }, [check])

  const update = release?.hasUpdate && release.latestVersion && release.releaseUrl &&
    release.latestVersion !== dismissedVersion
    ? { version: release.latestVersion, url: release.releaseUrl }
    : null

  return { check, update, version: release?.currentVersion, dismiss: setDismissedVersion }
}
