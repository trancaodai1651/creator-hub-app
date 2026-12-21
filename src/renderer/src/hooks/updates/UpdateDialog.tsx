import { useEffect, useRef } from 'react'
import type { useAppUpdate } from './useAppUpdate'

interface Props {
  appUpdate: ReturnType<typeof useAppUpdate>
  isDark: boolean
  busy: boolean
  t: (key: string, values?: Record<string, unknown>) => string
}

export function UpdateDialog({ appUpdate, isDark, busy, t }: Props) {
  const dialog = useRef<HTMLDialogElement>(null)
  const { update, progress, error } = appUpdate
  useEffect(() => {
    const element = dialog.current
    if (element && !element.open) element.showModal()
    return () => { if (element?.open) element.close() }
  }, [])
  if (!update) return null
  const stageKey = progress?.stage === 'verifying' ? 'updateVerifying'
    : progress?.stage === 'installing' ? 'updateInstalling'
    : progress?.stage === 'downloading' ? 'updateDownloading' : 'updateConnecting'
  return (
    <dialog ref={dialog} aria-labelledby="update-dialog-title"
      onCancel={event => { event.preventDefault(); if (!progress) appUpdate.dismiss() }}
      className={`fixed inset-0 m-auto w-[calc(100%-2rem)] max-w-[470px] rounded-2xl border p-6 shadow-2xl backdrop:bg-black/65 backdrop:backdrop-blur-sm ${isDark ? 'border-zinc-700 bg-zinc-900 text-zinc-100' : 'border-zinc-200 bg-white text-zinc-900'}`}>
      <h2 id="update-dialog-title" className="text-xl font-bold">{t('updateDialogTitle')}</h2>
      <p className="mt-2 text-sm text-red-500 font-semibold">{t('updateAvailable', { version: update.version })}</p>
      <p className="mt-2 text-sm opacity-75">{t('updateCurrentVersion', { version: update.currentVersion })}</p>
      {progress ? (
        <div className="mt-5" role="status" aria-live="polite">
          <p className="text-sm">{t('updateProgressDesc')}</p>
          <div className="mt-4 flex justify-between gap-3 text-sm font-semibold"><span>{t(stageKey)}</span><span>{progress.percent}%</span></div>
          <progress className="mt-2 h-3 w-full accent-red-600" value={progress.percent} max={100} aria-label={t(stageKey)} />
        </div>
      ) : (
        <>
          <p className="mt-4 text-sm leading-relaxed">{t(update.canInstall ? 'updateConfirm' : 'updateManualInstall')}</p>
          {update.size != null && <p className="mt-2 text-xs opacity-75">{t('updateSize', { size: (update.size / 1000000).toFixed(1) })}</p>}
          {busy && update.canInstall && <p className="mt-3 text-sm text-amber-500">{t('updateBusy')}</p>}
          {error && <div role="alert" className="mt-3 rounded-lg border border-red-500/30 p-3 text-sm text-red-500"><p className="font-semibold">{t('updateError')}</p><p className="mt-1 break-words">{error}</p><button type="button" className="mt-2 underline" onClick={() => void appUpdate.openRelease()}>{t('updateOpenRelease')}</button></div>}
          <div className="mt-6 flex flex-wrap justify-end gap-3">
            <button type="button" autoFocus className="rounded-lg border border-current/20 px-4 py-2 text-sm font-semibold" onClick={appUpdate.dismiss}>{t('updateLater')}</button>
            <button type="button" disabled={busy && update.canInstall} className="rounded-lg bg-red-600 px-4 py-2 text-sm font-semibold text-white disabled:opacity-40" onClick={() => void (update.canInstall ? appUpdate.install() : appUpdate.openRelease())}>{t(update.canInstall ? 'updateNow' : 'updateOpenRelease')}</button>
          </div>
        </>
      )}
    </dialog>
  )
}
