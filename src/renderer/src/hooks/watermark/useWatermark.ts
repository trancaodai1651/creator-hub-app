/* eslint-disable */
import { useEffect, useMemo, useRef, useState } from 'react'
import type { PointerEvent } from 'react'
import { convertFileSrc } from '@tauri-apps/api/core'
import { tauriApi } from '../../utils/tauriAdapter'
import { accountService } from '../../utils/accountService'
import type { HubSession } from '../../types/auth'
import { clampPosition, POSITION_PRESETS } from '../../modules/watermark/watermark.constants'
import type { WatermarkExportResult, WatermarkFitMode, WatermarkPosition, WatermarkPositionPreset, WatermarkRatio } from '../../modules/watermark/watermark.types'
import type { ExportCodec, ExportResolution } from '../../constants/export'

const isTauri = () => typeof window !== 'undefined' && Boolean((window as any).__TAURI_INTERNALS__ || (window as any).__TAURI__)

const previewSource = (path: string) => {
  if (!path) return ''
  if (/^(https?:|data:|blob:|asset:|file:)/i.test(path)) return path
  return isTauri() ? convertFileSrc(path) : path
}

export function useWatermark(setCustomModal: (modal: any) => void, session: HubSession | null = null, t: (key: string) => string = key => key) {
  const [videoPaths, setVideoPaths] = useState<string[]>([])
  const [logoPath, setLogoPath] = useState('')
  const [outputFolder, setOutputFolder] = useState('')
  const [ratio, setRatio] = useState<WatermarkRatio>('original')
  const [fitMode, setFitMode] = useState<WatermarkFitMode>('fit')
  const [positionPreset, setPositionPreset] = useState<WatermarkPositionPreset>('center')
  const [position, setPosition] = useState<WatermarkPosition>(POSITION_PRESETS[0].position)
  const [logoSize, setLogoSize] = useState(150)
  const [useGpu, setUseGpu] = useState(true)
  const [hardwareMode, setHardwareMode] = useState('max')
  const [codec, setCodec] = useState<ExportCodec>('h264')
  const [resolution, setResolution] = useState<ExportResolution>('original')
  const [gpuName, setGpuName] = useState('Đang quét GPU...')
  const [cpuName, setCpuName] = useState('Đang quét CPU...')
  const [isProcessing, setIsProcessing] = useState(false)
  const [progressPercent, setProgressPercent] = useState(0)
  const [progressMessage, setProgressMessage] = useState('')
  const dragActive = useRef(false)
  const batchRef = useRef({ index: 0, total: 1 })
  const videoPath = videoPaths[0] || ''

  useEffect(() => {
    let active = true
    void Promise.all([
      tauriApi.invoke<string>('get_gpu_name').catch(() => ''),
      tauriApi.invoke<string>('get_cpu_name').catch(() => ''),
    ]).then(([gpu, cpu]) => {
      if (!active) return
      const nextGpu = String(gpu || '').trim()
      const nextCpu = String(cpu || '').trim()
      if (nextGpu) setGpuName(nextGpu)
      if (nextCpu) setCpuName(nextCpu)
      if (nextGpu && !/không xác định|đang quét|chip đồ họa|gpu hệ thống/i.test(nextGpu)) setUseGpu(true)
      else setUseGpu(false)
    })
    return () => { active = false }
  }, [])

  useEffect(() => {
    let stop: (() => void) | undefined
    void tauriApi.on('watermark-progress', (data: any) => {
      const currentPercent = Math.max(0, Math.min(100, Number(data?.percent || 0)))
      const batch = batchRef.current
      setProgressPercent(Math.round(((batch.index * 100) + currentPercent) / batch.total))
      setProgressMessage(batch.total > 1 ? `Video ${batch.index + 1}/${batch.total}: ${data?.message || 'Đang xử lý watermark...'}` : (data?.message || 'Đang xử lý watermark...'))
    }).then(unlisten => { stop = unlisten })
    return () => stop?.()
  }, [])

  const videoPreviewUrl = useMemo(() => previewSource(videoPath), [videoPath])
  const logoPreviewUrl = useMemo(() => previewSource(logoPath), [logoPath])

  const chooseVideo = async () => {
    const path = await tauriApi.invoke<string | null>('select_video_file')
    if (path) setVideoPaths([path])
  }

  const chooseVideos = async () => {
    const files: any[] = await tauriApi.invoke('select_video_files')
    const paths = Array.from(new Set((files || []).map(file => typeof file === 'string' ? file : file?.path).filter(Boolean)))
    if (paths.length) setVideoPaths(paths)
  }

  const chooseVideoFolder = async () => {
    const folderPath = await tauriApi.invoke<string | null>('open_folder_dialog')
    if (!folderPath) return
    const paths = await tauriApi.invoke<string[]>('scan_video_folder', { folderPath })
    if (!paths?.length) {
      setCustomModal({ show: true, title: t('videoFolderTitle'), message: t('videoFolderEmpty') })
      return
    }
    setVideoPaths(Array.from(new Set(paths.filter(Boolean))))
  }

  const removeVideo = (path: string) => {
    setVideoPaths(current => current.filter(item => item !== path))
  }

  const chooseLogo = async () => {
    const path = await tauriApi.invoke<string | null>('open_logo_dialog')
    if (path) setLogoPath(path)
  }

  const chooseOutputFolder = async () => {
    const path = await tauriApi.invoke<string | null>('open_folder_dialog')
    if (path) setOutputFolder(path)
  }

  const applyPreset = (preset: WatermarkPositionPreset) => {
    setPositionPreset(preset)
    const found = POSITION_PRESETS.find(item => item.value === preset)
    if (found) setPosition(found.position)
  }

  const updatePositionFromPointer = (event: PointerEvent<HTMLElement>) => {
    const bounds = event.currentTarget.getBoundingClientRect()
    if (!bounds.width || !bounds.height) return
    setPositionPreset('custom')
    setPosition({
      x: clampPosition((event.clientX - bounds.left) / bounds.width),
      y: clampPosition((event.clientY - bounds.top) / bounds.height),
    })
  }

  const beginDrag = (event: PointerEvent<HTMLElement>) => {
    dragActive.current = true
    event.currentTarget.setPointerCapture?.(event.pointerId)
    updatePositionFromPointer(event)
  }

  const moveDrag = (event: PointerEvent<HTMLElement>) => {
    if (dragActive.current) updatePositionFromPointer(event)
  }

  const endDrag = (event: PointerEvent<HTMLElement>) => {
    dragActive.current = false
    if (event.currentTarget.hasPointerCapture?.(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId)
  }

  const exportVideo = async () => {
    const paths = videoPaths.filter(Boolean)
    if (paths.length === 0 || !logoPath) {
      setCustomModal({ show: true, title: 'THIẾU TỆP ĐẦU VÀO', message: 'Hãy chọn video và ảnh watermark trước khi xuất.' })
      return
    }
    setIsProcessing(true)
    setProgressPercent(0)
    batchRef.current = { index: 0, total: paths.length }
    setProgressMessage(paths.length > 1 ? `Đang chuẩn bị ${paths.length} video watermark...` : 'Đang chuẩn bị kết xuất watermark...')
    void accountService.track(session, { feature: 'watermark', action: 'export_start', resource: `${paths.length} video`, metadata: { ratio, fitMode, useGpu, position, videoCount: paths.length } })
    try {
      const responses: WatermarkExportResult[] = []
      for (let index = 0; index < paths.length; index += 1) {
        batchRef.current = { index, total: paths.length }
        setProgressMessage(`Đang xuất video ${index + 1}/${paths.length}...`)
        const response = await tauriApi.invoke<WatermarkExportResult>('watermark-video', {
          inputPath: paths[index],
          logoPath,
          outputDir: outputFolder,
          ratio,
          fitMode,
          positionX: position.x,
          positionY: position.y,
          logoSize,
          useGpu,
          videoEncoder: undefined,
          hardwareMode,
          codec,
          resolution,
        })
        if (!response?.success) throw new Error(response?.message || 'Không thể xuất watermark.')
        responses.push(response)
      }
      const usedFallback = responses.some(response => response.fallback)
      void accountService.track(session, { feature: 'watermark', action: 'export_success', resource: `${responses.length} video`, metadata: { videoCount: responses.length, fallback: usedFallback } })
      const outputNames = responses.map(response => response.path || response.message || '').filter(Boolean).join('\n')
      setCustomModal({ show: true, title: 'ĐÃ XUẤT WATERMARK', message: `Đã xuất ${responses.length}/${paths.length} video watermark.${outputNames ? `\n\n${outputNames}` : ''}${usedFallback ? '\n\nBộ mã hóa GPU không khả dụng, ứng dụng đã tự chuyển sang CPU.' : ''}` })
    } catch (error: any) {
      const message = `Video ${batchRef.current.index + 1}/${paths.length}: ${error?.message || String(error)}`
      void accountService.track(session, { feature: 'watermark', action: 'export_error', resource: `${paths.length} video`, metadata: { error: message, videoCount: paths.length } })
      setCustomModal({ show: true, title: 'LỖI XUẤT WATERMARK', message })
    } finally {
      setIsProcessing(false)
    }
  }

  return {
    videoPath, videoPaths, setVideoPaths, setVideoPath: (path: string) => setVideoPaths(path ? [path] : []), removeVideo, logoPath, setLogoPath, outputFolder, setOutputFolder,
    ratio, setRatio, fitMode, setFitMode, positionPreset, position, logoSize, setLogoSize,
    useGpu, setUseGpu, hardwareMode, setHardwareMode, codec, setCodec, resolution, setResolution,
    gpuName, cpuName, isProcessing, progressPercent,
    progressMessage, videoPreviewUrl, logoPreviewUrl, chooseVideo, chooseVideos, chooseVideoFolder, chooseLogo,
    chooseOutputFolder, applyPreset, beginDrag, moveDrag, endDrag, exportVideo,
  }
}
