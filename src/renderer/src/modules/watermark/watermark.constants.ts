import type { WatermarkPosition, WatermarkPositionPreset, WatermarkRatio } from './watermark.types'

export const WATERMARK_RATIOS: Array<{ value: WatermarkRatio; label: string; width: number; height: number }> = [
  { value: 'original', label: 'Bản gốc', width: 16, height: 9 },
  { value: '16:9', label: '16:9 ngang', width: 16, height: 9 },
  { value: '9:16', label: '9:16 dọc', width: 9, height: 16 },
  { value: '3:4', label: '3:4 dọc', width: 3, height: 4 },
  { value: '4:3', label: '4:3 ngang', width: 4, height: 3 },
  { value: '1:1', label: '1:1 vuông', width: 1, height: 1 },
]

export const POSITION_PRESETS: Array<{ value: WatermarkPositionPreset; label: string; position: WatermarkPosition }> = [
  { value: 'center', label: 'Chính giữa', position: { x: 0.5, y: 0.5 } },
  { value: 'top-left', label: 'Góc trái trên', position: { x: 0.04, y: 0.06 } },
  { value: 'top-right', label: 'Góc phải trên', position: { x: 0.92, y: 0.06 } },
  { value: 'bottom-left', label: 'Góc trái dưới', position: { x: 0.04, y: 0.86 } },
  { value: 'bottom-right', label: 'Góc phải dưới', position: { x: 0.92, y: 0.86 } },
]

export const clampPosition = (value: number) => Math.max(0.02, Math.min(0.96, value))

export const formatPath = (path: string) => path.split(/[/\\]/).pop() || path

export const ratioStyle = (ratio: WatermarkRatio) => {
  const item = WATERMARK_RATIOS.find(option => option.value === ratio) || WATERMARK_RATIOS[0]
  return { aspectRatio: `${item.width} / ${item.height}` }
}
