import { useCallback, useEffect, useRef, useState } from 'react'
import { tauriApi } from '../../utils/tauriAdapter'
import { visibleUpdate } from './updateState'
import type { ReleaseCheck } from './updateState'

const checkInterval = 60 * 60 * 1000
type Progress = { stage: 'connecting' | 'downloading' | 'verifying' | 'installing'; percent: number }

export function useAppUpdate() {
  const [release, setRelease] = useState<ReleaseCheck>()
  const [dismissed, setDismissed] = useState(false)
  const [progress, setProgress] = useState<Progress | null>(null)
  const [error, setError] = useState<string | null>(null)
  const pending = useRef<Promise<ReleaseCheck> | undefined>(undefined)
  const installing = useRef(false)

  const check = useCallback(async (manual = false) => {
    if (!pending.current) {
      pending.current = tauriApi.invoke<ReleaseCheck | undefined>('check-for-updates')
        .then(result => {
          if (!result) throw new Error('The desktop update service is unavailable.')
          if (!installing.current) setRelease(result)
          return result
        })
        .finally(() => { pending.current = undefined })
    }
    const result = await pending.current
    if (manual && result.hasUpdate && !installing.current) { setDismissed(false); setError(null) }
    return result
  }, [])

  useEffect(() => {
    const checkQuietly = () => { if (!installing.current) void check().catch(() => {}) }
    const startup = window.setTimeout(checkQuietly, 2200)
    const periodic = window.setInterval(checkQuietly, checkInterval)
    window.addEventListener('online', checkQuietly)
    return () => {
      window.clearTimeout(startup)
      window.clearInterval(periodic)
      window.removeEventListener('online', checkQuietly)
    }
  }, [check])

  useEffect(() => {
    let disposed = false
    let unlisten: (() => void) | undefined
    void tauriApi.on('update-progress', payload => {
      if (!installing.current || disposed) return
      if (['downloading', 'verifying', 'installing'].includes(payload?.stage)) {
        setProgress({ stage: payload.stage, percent: Math.max(0, Math.min(100, Number(payload.percent) || 0)) })
      }
    }).then(cleanup => { if (disposed) cleanup(); else unlisten = cleanup }).catch(() => {})
    return () => { disposed = true; unlisten?.() }
  }, [])

  const update = visibleUpdate(release, dismissed)
  const dismiss = () => { if (!installing.current) { setDismissed(true); setError(null) } }
  const install = async () => {
    if (!update?.canInstall || installing.current) return
    installing.current = true
    setError(null)
    setProgress({ stage: 'connecting', percent: 0 })
    try {
      const result = await tauriApi.invoke<{ success: boolean }>('trigger-auto-update', { expectedVersion: update.version })
      if (!result?.success) throw new Error('Installer was not launched.')
      // Native side exits the app after handing off to the installer.
      setProgress({ stage: 'installing', percent: 100 })
    } catch (error) {
      installing.current = false
      setProgress(null)
      setError(String(error))
    }
  }
  const openRelease = async () => {
    if (!update || installing.current) return
    setError(null)
    try { await tauriApi.invoke('open-external-url', { url: update.url }) }
    catch (error) { setError(String(error)) }
  }

  return { check, update, version: release?.currentVersion, dismiss, install, openRelease, error, progress }
}
