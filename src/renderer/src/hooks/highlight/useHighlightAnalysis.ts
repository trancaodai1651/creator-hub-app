import { useEffect, useRef, useState } from 'react'
import { tauriApi } from '../../utils/tauriAdapter'
import { analysisBounds, sourceSuggestions, validHighlightWindow } from './types'
import type { HighlightReport, HighlightSegment } from './types'

type Translator = (key: string, data?: Record<string, unknown>) => string
type Progress = { stage: string; percent: number; videoPath: string }

export function useHighlightAnalysis(t: Translator, setCustomModal: (modal: any) => void,
  groqKey: string, geminiKey: string, language: string, shortLimit?: number) {
  const [highlightSegments, setHighlightSegments] = useState<HighlightSegment[]>([])
  const [highlightReports, setHighlightReports] = useState<HighlightReport[]>([])
  const [highlightAnalyzing, setHighlightAnalyzing] = useState(false)
  const [highlightAnalysisMessage, setHighlightAnalysisMessage] = useState('')
  const [highlightAnalysisProgress, setHighlightAnalysisProgress] = useState<Progress | null>(null)
  const [highlightAnalysisMin, setHighlightAnalysisMin] = useState(30)
  const [highlightAnalysisMax, setHighlightAnalysisMax] = useState(90)
  const [highlightAnalysisCount, setHighlightAnalysisCount] = useState(6)
  const [highlightUseSpeech, setHighlightUseSpeech] = useState(false)
  const [highlightUseVision, setHighlightUseVision] = useState(false)
  const active = useRef(false)
  const scanningPath = useRef('')

  useEffect(() => {
    let disposed = false
    let unlisten: (() => void) | undefined
    void tauriApi.on('highlight-analysis-progress', (data: Progress) => {
      if (!disposed && active.current && data?.videoPath === scanningPath.current) {
        setHighlightAnalysisProgress(data)
      }
    }).then(cleanup => { if (disposed) cleanup(); else unlisten = cleanup }).catch(() => {})
    return () => { disposed = true; unlisten?.() }
  }, [])

  const analyzeHighlightVideos = async (paths: string[]) => {
    const unique = [...new Set(paths.filter(Boolean))]
    if (!unique.length || active.current) return
    active.current = true
    setHighlightAnalyzing(true)
    const errors: string[] = []
    let total = 0
    try {
      for (const [index, videoPath] of unique.entries()) {
        scanningPath.current = videoPath
        setHighlightAnalysisProgress({ stage: 'frames', percent: 0, videoPath })
        setHighlightAnalysisMessage(t('highlightAnalyzingVideo', { index: index + 1, total: unique.length }))
        try {
          const result = await tauriApi.invoke<HighlightReport & { success: boolean }>('analyze-highlight-video', {
            videoPath, apiKey: highlightUseSpeech && groqKey.trim() ? groqKey : null,
            geminiKey: highlightUseVision && geminiKey.trim() ? geminiKey : null,
            analysisLanguage: language,
            ...analysisBounds(highlightAnalysisMin, highlightAnalysisMax, shortLimit),
            targetCount: Math.max(1, Math.min(20, Math.round(highlightAnalysisCount) || 6))
          })
          if (!result?.success || !result.frameCount || !Number.isFinite(result.durationSecs)) throw new Error(t('highlightAnalysisFailed'))
          const { segments: _, ...report } = result
          const additions = sourceSuggestions(result, () => crypto.randomUUID())
          total += additions.length
          setHighlightReports(current => [...current.filter(item => item.videoPath !== videoPath), { ...report, segments: [] }])
          // Reanalysis replaces only automatic proposals; manually edited cuts survive.
          setHighlightSegments(current => {
            const kept = current.filter(item => item.videoPath !== videoPath || !item.generated)
            const seen = new Set(kept.map(item => `${item.videoPath}:${item.startSecs}:${item.endSecs}`))
            return [...kept, ...additions.filter(item => !seen.has(`${item.videoPath}:${item.startSecs}:${item.endSecs}`))]
          })
        } catch (error) { errors.push(`${videoPath.split(/[/\\]/).pop()}: ${String(error)}`) }
      }
      setHighlightAnalysisMessage(t('highlightAnalysisComplete', { count: total }))
      if (errors.length) setCustomModal({ show: true, title: t('highlightAnalysisFailed'), message: errors.join('\n') })
    } finally {
      active.current = false
      scanningPath.current = ''
      setHighlightAnalyzing(false)
      setHighlightAnalysisProgress(null)
    }
  }

  const chooseHighlightVideos = async () => {
    if (active.current) return
    const files = await tauriApi.invoke<any[]>('select_video_files')
    await analyzeHighlightVideos((files || []).map(file => typeof file === 'string' ? file : file?.path).filter(Boolean))
  }
  const chooseHighlightFolder = async () => {
    if (active.current) return
    const folderPath = await tauriApi.invoke<string | null>('open_folder_dialog')
    if (!folderPath) return
    const paths = await tauriApi.invoke<string[]>('scan_video_folder', { folderPath })
    if (!paths?.length) {
      setCustomModal({ show: true, title: t('videoFolderTitle'), message: t('videoFolderEmpty') })
      return
    }
    await analyzeHighlightVideos(paths)
  }
  const addHighlightSegment = (path?: string) => {
    const source = highlightReports.find(item => item.videoPath === path) || highlightReports[0]
    if (!source) return
    setHighlightSegments(current => [...current, { id: crypto.randomUUID(), videoPath: source.videoPath,
      startSecs: 0, endSecs: Math.min(source.durationSecs, analysisBounds(highlightAnalysisMin, highlightAnalysisMax, shortLimit).minSecs),
      sourceDuration: source.durationSecs, fps: source.fps, generated: false }])
  }
  const updateHighlightSegment = (id: string, patch: Partial<HighlightSegment>) => {
    setHighlightSegments(current => current.map(item => item.id === id ? { ...item, ...patch,
      generated: false, score: undefined, localScore: undefined, visualSummary: undefined, visualReason: undefined, text: undefined, moments: undefined } : item))
  }
  const removeHighlightSegment = (id: string) => setHighlightSegments(current => current.filter(item => item.id !== id))

  return { highlightSegments, highlightReports, highlightAnalyzing, highlightAnalysisMessage, highlightAnalysisProgress,
    highlightAnalysisMin, setHighlightAnalysisMin, highlightAnalysisMax, setHighlightAnalysisMax,
    highlightAnalysisCount, setHighlightAnalysisCount, highlightUseSpeech, setHighlightUseSpeech, highlightUseVision, setHighlightUseVision,
    highlightSpeechConfigured: Boolean(groqKey.trim()), highlightVisionConfigured: Boolean(geminiKey.trim()),
    analyzeHighlightVideos, chooseHighlightVideos, chooseHighlightFolder, addHighlightSegment, updateHighlightSegment, removeHighlightSegment,
    highlightCanExport: highlightSegments.length > 0 && highlightSegments.every(validHighlightWindow) }
}
