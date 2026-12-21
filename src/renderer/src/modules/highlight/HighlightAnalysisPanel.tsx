import { useEffect, useRef, useState } from 'react'
import { convertFileSrc } from '@tauri-apps/api/core'
import type { useHighlightAnalysis } from '../../hooks/highlight/useHighlightAnalysis'
import { validHighlightWindow } from '../../hooks/highlight/types'
import type { HighlightSegment } from '../../hooks/highlight/types'

type Analysis = ReturnType<typeof useHighlightAnalysis>
type Props = { analysis: Analysis; isDark: boolean; exporting: boolean; t: (key: string, data?: Record<string, unknown>) => string }
const name = (path: string) => path.split(/[/\\]/).pop() || path
const pct = (value: number) => Math.round(value * 100)
const time = (value: number) => {
  if (!Number.isFinite(value)) return '—'
  const minutes = Math.floor(value / 60)
  return `${String(minutes).padStart(2, '0')}:${(value - minutes * 60).toFixed(3).padStart(6, '0')}`
}
const button = 'rounded-xl border border-current/15 px-3 py-2 text-xs font-semibold hover:bg-current/5 disabled:opacity-40'
const input = 'mt-1 h-10 w-full rounded-xl border border-current/15 bg-transparent px-2 text-sm'

export function HighlightAnalysisPanel({ analysis: a, isDark, exporting, t }: Props) {
  const [previewId, setPreviewId] = useState('')
  const [playhead, setPlayhead] = useState(0)
  const [previewError, setPreviewError] = useState(false)
  const player = useRef<HTMLVideoElement>(null)
  const playInterval = useRef(false)
  const selected = a.highlightSegments.find(segment => segment.id === previewId)
  const busy = a.highlightAnalyzing || exporting
  useEffect(() => {
    setPreviewError(false)
    playInterval.current = false
    player.current?.pause()
    if (selected && player.current?.readyState) player.current.currentTime = Math.max(0, selected.startSecs)
  }, [previewId, selected?.videoPath])

  const show = (segment: HighlightSegment) => { setPreviewId(segment.id); setPlayhead(segment.startSecs) }
  const play = async () => {
    if (!selected || !player.current || !validHighlightWindow(selected)) return
    player.current.currentTime = selected.startSecs
    playInterval.current = true
    await player.current.play().catch(() => setPreviewError(true))
  }
  const mark = (key: 'startSecs' | 'endSecs') => {
    if (!selected || !player.current) return
    const timestamp = Math.round(player.current.currentTime * 1000000) / 1000000
    a.updateHighlightSegment(selected.id, { [key]: timestamp })
  }
  const progress = a.highlightAnalysisProgress
  const stage = progress ? ({ frames: 'highlightStageFrames', audio: 'highlightStageAudio', speech: 'highlightStageSpeech',
    ranking: 'highlightStageRanking', vision: 'highlightStageVision', complete: 'highlightAnalysisDone' } as Record<string, string>)[progress.stage] || 'highlightStageFrames' : 'highlightStageFrames'
  const status = (value: string) => t(({ off: 'highlightStatusOff', complete: 'highlightAnalysisDone', failed: 'highlightStatusFailed',
    partial: 'highlightStatusPartial', noAudio: 'highlightStatusNoAudio', noCandidates: 'highlightStatusNoCandidates' } as Record<string, string>)[value] || 'highlightStatusOff')
  return (
    <section className={`rounded-[28px] border p-4 shadow-sm sm:p-5 ${isDark ? 'border-white/10 bg-white/[0.06]' : 'border-zinc-200/80 bg-white/90'}`}>
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-current/10 pb-4">
        <div><h2 className="text-base font-semibold">{t('highlightAnalysisTitle')}</h2><p className="mt-1 text-xs opacity-65">{t('highlightAnalysisExplain')}</p></div>
        <div className="flex gap-2"><button disabled={busy} type="button" className="rounded-xl bg-blue-500 px-4 py-2 text-xs font-semibold text-white disabled:opacity-40" onClick={() => void a.chooseHighlightVideos()}>{t('highlightSelectVideos')}</button><button disabled={busy} type="button" className={button} onClick={() => void a.chooseHighlightFolder()}>{t('highlightSelectFolder')}</button></div>
      </div>
      <div className="mt-4 grid grid-cols-3 gap-3">
        <label className="text-xs opacity-80">{t('highlightMinSeconds')}<input disabled={busy} className={input} type="number" min={1} max={600} value={a.highlightAnalysisMin} onChange={e => a.setHighlightAnalysisMin(Number(e.target.value))}/></label>
        <label className="text-xs opacity-80">{t('highlightMaxSeconds')}<input disabled={busy} className={input} type="number" min={1} max={900} value={a.highlightAnalysisMax} onChange={e => a.setHighlightAnalysisMax(Number(e.target.value))}/></label>
        <label className="text-xs opacity-80">{t('highlightMaxClips')}<input disabled={busy} className={input} type="number" min={1} max={20} value={a.highlightAnalysisCount} onChange={e => a.setHighlightAnalysisCount(Number(e.target.value))}/></label>
      </div>
      <div className="mt-3 space-y-2 rounded-xl border border-current/10 p-3 text-xs">
        <label className="flex items-start gap-2"><input className="mt-0.5 accent-blue-500" type="checkbox" disabled={busy || !a.highlightSpeechConfigured} checked={a.highlightUseSpeech} onChange={e => a.setHighlightUseSpeech(e.target.checked)} /><span>{t('highlightSpeechOptIn')}{!a.highlightSpeechConfigured && <span className="block opacity-55">{t('highlightMissingGroq')}</span>}</span></label>
        <label className="flex items-start gap-2"><input className="mt-0.5 accent-blue-500" type="checkbox" disabled={busy || !a.highlightVisionConfigured} checked={a.highlightUseVision} onChange={e => a.setHighlightUseVision(e.target.checked)} /><span>{t('highlightVisionOptIn')}{!a.highlightVisionConfigured && <span className="block opacity-55">{t('highlightMissingGemini')}</span>}</span></label>
      </div>
      {progress && <div role="status" aria-live="polite" className="mt-4 rounded-xl border border-blue-500/20 p-3 text-sm">
        <p className="truncate font-semibold">{name(progress.videoPath)}</p><div className="mt-2 flex justify-between text-xs"><span>{t(stage)}</span><span>{progress.percent}%</span></div><progress className="mt-2 h-2 w-full accent-blue-500" value={progress.percent} max={100}/><p className="mt-1 text-xs opacity-60">{a.highlightAnalysisMessage}</p></div>}
      {a.highlightReports.length > 0 && <div className="mt-4 space-y-2">
        {a.highlightReports.map(report => <div key={report.videoPath} className="rounded-xl border border-current/10 p-3 text-xs">
          <div className="flex flex-wrap items-center justify-between gap-2"><p title={report.videoPath} className="min-w-0 truncate font-semibold">{name(report.videoPath)}</p><div className="flex gap-1"><button disabled={busy} type="button" className={button} onClick={() => void a.analyzeHighlightVideos([report.videoPath])}>{t('highlightAnalyzeAgain')}</button><button disabled={busy} type="button" className={button} onClick={() => a.addHighlightSegment(report.videoPath)}>{t('highlightAddManual')}</button></div></div>
          <p className="mt-2 opacity-75">{t('highlightReportStats', { frames: report.frameCount.toLocaleString(), seconds: report.scannedSeconds, scenes: report.sceneCount, audio: report.audioWindows })}</p>
          <p className="mt-1 opacity-70">{t('highlightSpeechLabel')}: {status(report.speechStatus)} · {t('highlightVisionLabel')}: {status(report.visionStatus)} ({report.visionFrames})</p>
          {report.audioStatus === 'failed' && <p className="mt-1 text-amber-500">{t('highlightAudioFailed')}</p>}
        </div>)}
      </div>}
      {selected && <div className="mt-4 rounded-xl border border-blue-500/30 p-3">
        <div className="flex justify-between gap-2 text-xs"><span className="truncate font-semibold">{name(selected.videoPath)}</span><button type="button" className={button} onClick={() => setPreviewId('')}>{t('closeDialog')}</button></div>
        <video key={selected.videoPath} ref={player} src={convertFileSrc(selected.videoPath)} controls preload="metadata" className="mt-2 max-h-64 w-full rounded-lg bg-black"
          onLoadedMetadata={e => { e.currentTarget.currentTime = Math.min(e.currentTarget.duration, Math.max(0, selected.startSecs)); setPlayhead(e.currentTarget.currentTime) }}
          onTimeUpdate={e => { const current = e.currentTarget.currentTime; setPlayhead(current); if (playInterval.current && current >= selected.endSecs) { e.currentTarget.pause(); playInterval.current = false } }}
          onError={() => setPreviewError(true)} />
        {previewError && <p className="mt-2 text-xs text-amber-500">{t('highlightPreviewUnsupported')}</p>}
        <div className="mt-2 flex flex-wrap items-center gap-2"><span className="font-mono text-xs">{time(playhead)}</span><button className={button} type="button" disabled={busy || previewError || !validHighlightWindow(selected)} onClick={() => void play()}>{t('highlightPlayCut')}</button><button className={button} type="button" disabled={busy || previewError} onClick={() => mark('startSecs')}>{t('highlightMarkStart')}</button><button className={button} type="button" disabled={busy || previewError} onClick={() => mark('endSecs')}>{t('highlightMarkEnd')}</button></div>
      </div>}
      <div className="mt-4 space-y-3">
        {a.highlightSegments.map((segment, index) => {
          const valid = validHighlightWindow(segment)
          return <article key={segment.id} className={`rounded-xl border p-3 ${valid ? 'border-current/10' : 'border-red-500/60'} ${selected?.id === segment.id ? 'ring-1 ring-blue-500/60' : ''}`}>
            <div className="flex flex-wrap items-center justify-between gap-2"><div className="min-w-0"><p title={segment.videoPath} className="truncate text-sm font-semibold">{index + 1}. {name(segment.videoPath)}</p><p className="mt-1 font-mono text-xs opacity-75">{time(segment.startSecs)} – {time(segment.endSecs)} ({Math.max(0, segment.endSecs - segment.startSecs).toFixed(3)}s)</p></div>
              {segment.score != null && <span className="rounded-lg bg-blue-500/10 px-2 py-1 text-xs font-semibold text-blue-500">{t('highlightScore')}: {pct(segment.score)}%</span>}
            </div>
            {segment.visualSummary && <p className="mt-2 text-xs">{segment.visualSummary}</p>}
            {segment.visualReason && <p className="mt-1 text-xs opacity-70">{segment.visualReason}</p>}
            {segment.text && <details className="mt-2 text-xs"><summary className="cursor-pointer font-medium">{t('highlightTranscript')}</summary><p className="mt-1 whitespace-pre-wrap opacity-80">{segment.text}</p></details>}
            <div className="mt-3 grid grid-cols-2 gap-3"><label className="text-xs">{t('highlightStartSecs')}<input disabled={busy} className={input} type="number" min={0} max={segment.sourceDuration} step="0.001" value={Number(segment.startSecs.toFixed(6))} onChange={e => a.updateHighlightSegment(segment.id, { startSecs: Number(e.target.value) })}/></label><label className="text-xs">{t('highlightEndSecs')}<input disabled={busy} className={input} type="number" min={0} max={segment.sourceDuration} step="0.001" value={Number(segment.endSecs.toFixed(6))} onChange={e => a.updateHighlightSegment(segment.id, { endSecs: Number(e.target.value) })}/></label></div>
            {!valid && <p className="mt-1 text-xs text-red-500">{t('highlightInvalidCut')}</p>}
            {segment.moments?.length ? <details className="mt-2 text-xs"><summary className="cursor-pointer font-semibold">{t('highlightSecondDetails')}</summary>
              <div className="mt-2 flex h-9 items-end gap-px overflow-hidden rounded bg-current/5" aria-label={t('highlightSecondDetails')}>{segment.moments.map(moment => <div key={moment.second} className="min-w-[1px] flex-1 bg-blue-500/80" style={{ height: `${Math.max(4, pct(moment.score))}%` }} title={`${time(moment.second)} · ${pct(moment.score)}%`}/>)}</div>
              <div className="mt-2 max-h-48 overflow-auto"><table className="w-full text-right tabular-nums"><thead className="sticky top-0 bg-zinc-100 text-zinc-800 dark:bg-zinc-800 dark:text-zinc-100"><tr><th className="px-2 py-1 text-left">{t('highlightSecond')}</th><th>{t('highlightFrames')}</th><th>{t('highlightMotion')}</th><th>{t('highlightScenes')}</th><th>{t('highlightAudio')}</th><th>{t('highlightSpeechLabel')}</th></tr></thead><tbody>{segment.moments.map(moment => <tr key={moment.second} className="border-t border-current/10"><td className="px-2 py-1 text-left">{time(moment.second)}</td><td>{moment.frames}</td><td>{moment.motion.toFixed(1)}</td><td>{moment.scenes}</td><td>{pct(moment.audio)}%</td><td>{pct(moment.speech)}%</td></tr>)}</tbody></table></div>
            </details> : null}
            <div className="mt-3 flex justify-end gap-2"><button type="button" className={button} onClick={() => show(segment)}>{t('highlightPreview')}</button><button disabled={busy} type="button" className={`${button} text-red-500`} onClick={() => a.removeHighlightSegment(segment.id)}>{t('highlightRemoveCut')}</button></div>
          </article>
        })}
      </div>
      {!busy && a.highlightReports.length === 0 && <p className="mt-5 text-sm opacity-60">{t('highlightSelectOneOrMore')}</p>}
      {!busy && a.highlightReports.length > 0 && a.highlightSegments.length === 0 && <p className="mt-4 text-xs text-amber-500">{t('highlightNoCandidates')}</p>}
    </section>
  )
}
