export type ExportCodec = 'h264' | 'h265'
export type ExportResolution = 'original' | '1080p' | '4k'

export const EXPORT_CODECS: Array<{ value: ExportCodec; label: string }> = [
  { value: 'h264', label: 'H.264' },
  { value: 'h265', label: 'H.265' },
]

export const EXPORT_RESOLUTIONS: Array<{ value: ExportResolution; label: string }> = [
  { value: 'original', label: 'Chất lượng gốc' },
  { value: '1080p', label: '1080P' },
  { value: '4k', label: '4K' },
]
