export type WatermarkRatio = 'original' | '16:9' | '9:16' | '3:4' | '4:3' | '1:1'
export type WatermarkFitMode = 'fill' | 'fit'
export type WatermarkPositionPreset = 'center' | 'top-left' | 'top-right' | 'bottom-left' | 'bottom-right' | 'custom'

export interface WatermarkPosition {
  x: number
  y: number
}

export interface WatermarkExportResult {
  success: boolean
  path?: string
  encoder?: string
  fallback?: boolean
  message?: string
}
