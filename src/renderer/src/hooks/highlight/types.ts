export interface HighlightMoment {
  second: number
  frames: number
  motion: number
  score: number
  scenes: number
  audio: number
  dark: number
  speech: number
}

export interface HighlightSegment {
  id: string
  videoPath: string
  startSecs: number
  endSecs: number
  sourceDuration?: number
  fps?: number
  score?: number
  localScore?: number
  text?: string
  visualSummary?: string
  visualReason?: string
  moments?: HighlightMoment[]
  generated?: boolean
}

export interface HighlightReport {
  videoPath: string
  durationSecs: number
  fps: number
  frameCount: number
  scannedSeconds: number
  sceneCount: number
  audioWindows: number
  audioStatus: string
  speechStatus: string
  wordCount: number
  visionStatus: string
  visionFrames: number
  segments: Omit<HighlightSegment, 'videoPath'>[]
}

export function validHighlightWindow(segment: Pick<HighlightSegment, 'startSecs' | 'endSecs' | 'sourceDuration'>) {
  const { startSecs, endSecs, sourceDuration } = segment
  return Number.isFinite(startSecs) && Number.isFinite(endSecs) && startSecs >= 0 && endSecs > startSecs &&
    (sourceDuration === undefined || endSecs <= sourceDuration + 0.00001)
}

export function analysisBounds(min: number, max: number, shortLimit?: number) {
  const maximum = Math.max(1, Math.min(900, Number.isFinite(shortLimit) ? shortLimit! : 900))
  const lower = Math.min(maximum, Math.max(1, Number.isFinite(min) ? min : 30))
  return { minSecs: lower, maxSecs: Math.min(maximum, Math.max(lower, Number.isFinite(max) ? max : 90)) }
}

export function sourceSuggestions(report: HighlightReport, id: () => string): HighlightSegment[] {
  if (!Array.isArray(report.segments)) return []
  return report.segments.filter(item => validHighlightWindow({ ...item, sourceDuration: report.durationSecs }))
    .map(item => ({ ...item, id: id(), videoPath: report.videoPath, sourceDuration: report.durationSecs, fps: report.fps, generated: true }))
}
