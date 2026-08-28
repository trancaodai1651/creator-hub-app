/* eslint-disable */
import React from 'react'
import { EXPORT_CODECS, EXPORT_RESOLUTIONS } from '../../constants/export'
import { POSITION_PRESETS, WATERMARK_RATIOS, formatPath, ratioStyle } from './watermark.constants'
import type { WatermarkPositionPreset, WatermarkRatio } from './watermark.types'

interface WatermarkTabProps {
  watermark: any
  isDark: boolean
  t: (key: string, replaceData?: any) => string
}

const fieldClass = (isDark: boolean) => `mt-2 h-11 w-full rounded-2xl border px-3 text-sm outline-none transition focus:border-red-400 focus:ring-4 focus:ring-red-500/10 ${isDark ? 'border-white/10 bg-white/[0.08] text-white' : 'border-zinc-200 bg-white/92 text-zinc-800'}`
const panelClass = (isDark: boolean) => `rounded-[28px] border p-4 shadow-sm sm:p-5 ${isDark ? 'border-white/10 bg-white/[0.055]' : 'border-zinc-200/85 bg-white/88'}`

export const WatermarkTab: React.FC<WatermarkTabProps> = ({ watermark, isDark, t }) => {
  const currentRatio = WATERMARK_RATIOS.find(item => item.value === watermark.ratio) || WATERMARK_RATIOS[0]
  const logoStyle = {
    left: `${watermark.position.x * 100}%`,
    top: `${watermark.position.y * 100}%`,
    width: `${Math.max(64, Math.min(220, watermark.logoSize / 5))}px`,
  }

  return (
    <div className="flex h-full min-h-0 flex-col gap-4 overflow-hidden p-4 sm:p-5">
      <header className="flex shrink-0 flex-wrap items-end justify-between gap-4">
        <div className="min-w-0">
          <p className="text-[11px] font-semibold uppercase tracking-[0.18em] text-red-500">Công cụ thương hiệu</p>
          <h1 className="mt-1 truncate text-2xl font-semibold sm:text-3xl">Đóng dấu watermark</h1>
          <p className="mt-1 max-w-2xl text-sm opacity-60">Xem vị trí watermark theo từng tỉ lệ, chọn Fill hoặc Fit rồi xuất video mới.</p>
        </div>
        <span className={`rounded-full border px-3 py-2 text-xs ${isDark ? 'border-white/10 bg-white/[0.05]' : 'border-zinc-200 bg-white/70'}`}>{currentRatio.label}</span>
      </header>

      <div className="custom-scrollbar min-h-0 flex-1 overflow-y-auto pr-1">
        <div className="grid items-start gap-4 xl:grid-cols-[minmax(0,1.12fr)_minmax(360px,.88fr)]">
          <section className={panelClass(isDark)}>
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-current/10 pb-4">
              <div><h2 className="text-base font-semibold">Xem trước</h2><p className="mt-1 text-xs opacity-55">Kéo watermark trực tiếp trên khung hình để đổi vị trí.</p></div>
              <span className="rounded-full bg-red-500/10 px-3 py-1.5 text-[11px] font-medium text-red-500">{watermark.fitMode === 'fit' ? 'Giữ trọn khung' : 'Lấp đầy khung'}</span>
            </div>
            <div className="mt-4 flex min-h-[420px] items-center justify-center rounded-[26px] border border-dashed border-current/15 bg-black/[0.06] p-4 sm:min-h-[520px]">
              <div className="relative w-full max-w-[620px] cursor-crosshair overflow-hidden rounded-[24px] bg-black shadow-2xl" style={{ ...ratioStyle(watermark.ratio), touchAction: 'none' }} onPointerDown={watermark.beginDrag} onPointerMove={watermark.moveDrag} onPointerUp={watermark.endDrag} onPointerCancel={watermark.endDrag}>
                {watermark.videoPreviewUrl ? <video src={watermark.videoPreviewUrl} muted controls className={`h-full w-full ${watermark.fitMode === 'fit' ? 'object-contain' : 'object-cover'}`} /> : <div className="flex h-full min-h-[260px] items-center justify-center px-8 text-center text-sm text-white/65">Chọn video để xem trước khung hình.</div>}
                {watermark.logoPreviewUrl ? <img src={watermark.logoPreviewUrl} alt="Watermark xem trước" className="pointer-events-none absolute select-none object-contain drop-shadow-lg" style={logoStyle} draggable={false} /> : watermark.videoPreviewUrl ? <div className="pointer-events-none absolute left-1/2 top-1/2 -translate-x-1/2 -translate-y-1/2 rounded-2xl border border-dashed border-white/45 px-4 py-3 text-xs text-white/70">Chọn ảnh watermark</div> : null}
              </div>
            </div>
            <p className="mt-3 text-center text-xs opacity-55">Tọa độ neo: {Math.round(watermark.position.x * 100)}% ngang · {Math.round(watermark.position.y * 100)}% dọc</p>
          </section>

          <div className="space-y-4">
            <section className={panelClass(isDark)}>
              <div className="border-b border-current/10 pb-4"><h2 className="text-base font-semibold">Tệp đầu vào</h2><p className="mt-1 text-xs opacity-55">{t('watermarkInputBatchDesc')}</p></div>
              <div className="mt-4 space-y-3">
                <div className="flex flex-wrap gap-2"><button type="button" onClick={() => void watermark.chooseVideo()} className="h-11 rounded-2xl bg-red-500 px-4 text-xs font-semibold text-white transition hover:bg-red-600">{t('watermarkChooseOne')}</button><button type="button" onClick={() => void watermark.chooseVideos()} className="h-11 rounded-2xl border border-red-500/25 px-4 text-xs font-semibold text-red-500 transition hover:bg-red-500/5">{t('watermarkChooseMany')}</button><button type="button" onClick={() => void watermark.chooseVideoFolder()} className="h-11 rounded-2xl border border-current/10 px-4 text-xs font-semibold transition hover:bg-current/5">{t('watermarkChooseFolder')}</button></div>
                <input readOnly value={watermark.videoPaths.length === 1 ? formatPath(watermark.videoPaths[0]) : watermark.videoPaths.length > 1 ? t('watermarkSelectedCount', { count: watermark.videoPaths.length }) : t('watermarkNoVideo')} className={`w-full ${fieldClass(isDark)}`} />
                {watermark.videoPaths.length > 0 && <div className={`max-h-36 space-y-1 overflow-y-auto rounded-2xl border p-2 ${isDark ? 'border-white/10 bg-white/[0.03]' : 'border-zinc-200 bg-zinc-50/80'}`}>{watermark.videoPaths.map((path: string) => <div key={path} className="flex items-center gap-2 rounded-xl px-2 py-1.5 text-xs"><span className="min-w-0 flex-1 truncate" title={path}>{formatPath(path)}</span><button type="button" onClick={() => watermark.removeVideo(path)} className="shrink-0 rounded-lg px-2 py-1 text-red-500 hover:bg-red-500/10" aria-label={t('watermarkRemoveVideo', { name: formatPath(path) })}>×</button></div>)}</div>}
                <div className="flex gap-2"><input readOnly value={formatPath(watermark.logoPath) || 'Chưa chọn watermark'} className={`min-w-0 flex-1 ${fieldClass(isDark)}`} /><button type="button" onClick={() => void watermark.chooseLogo()} className="mt-2 h-11 shrink-0 rounded-2xl border border-current/10 px-4 text-xs font-semibold transition hover:bg-black/5 dark:hover:bg-white/10">Chọn ảnh</button></div>
              </div>
            </section>

            <section className={panelClass(isDark)}>
              <div className="border-b border-current/10 pb-4"><h2 className="text-base font-semibold">Khung hình và đầu ra</h2><p className="mt-1 text-xs opacity-55">Chọn tỉ lệ, cách đặt watermark, bộ mã hóa và độ phân giải.</p></div>
              <div className="mt-4 grid grid-cols-2 gap-2 sm:grid-cols-3">{WATERMARK_RATIOS.map(option => <button key={option.value} type="button" onClick={() => watermark.setRatio(option.value as WatermarkRatio)} className={`rounded-2xl border px-3 py-3 text-left text-xs transition ${watermark.ratio === option.value ? 'border-red-400 bg-red-500/10 text-red-500' : isDark ? 'border-white/10 bg-white/[0.03] hover:bg-white/[0.08]' : 'border-zinc-200 bg-white/65 hover:bg-zinc-50'}`}><span className="block font-semibold">{option.label}</span><span className="mt-1 block opacity-55">{option.value === 'original' ? 'Không đổi' : option.value}</span></button>)}</div>
              <div className="mt-4 grid grid-cols-2 gap-3"><label className="text-[11px] font-medium opacity-70">Cách xử lý khung<select value={watermark.fitMode} onChange={event => watermark.setFitMode(event.target.value)} className={fieldClass(isDark)}><option value="fit">Fit · giữ trọn</option><option value="fill">Fill · lấp đầy</option></select></label><label className="text-[11px] font-medium opacity-70">Vị trí nhanh<select value={watermark.positionPreset} onChange={event => watermark.applyPreset(event.target.value as WatermarkPositionPreset)} className={fieldClass(isDark)}><option value="custom">Tùy chỉnh kéo thả</option>{POSITION_PRESETS.map(preset => <option key={preset.value} value={preset.value}>{preset.label}</option>)}</select></label></div>
              <div className="mt-4 grid grid-cols-2 gap-3"><label className="text-[11px] font-medium opacity-70">Định dạng nén<select value={watermark.codec} onChange={event => watermark.setCodec(event.target.value)} className={fieldClass(isDark)}>{EXPORT_CODECS.map(option => <option key={option.value} value={option.value}>{option.label}</option>)}</select></label><label className="text-[11px] font-medium opacity-70">Độ phân giải<select value={watermark.resolution} onChange={event => watermark.setResolution(event.target.value)} className={fieldClass(isDark)}>{EXPORT_RESOLUTIONS.map(option => <option key={option.value} value={option.value}>{option.label}</option>)}</select></label></div>
            </section>

            <section className={panelClass(isDark)}>
              <div className="flex items-center justify-between gap-3"><label className="text-sm font-semibold">Kích thước watermark</label><span className="text-sm font-semibold text-red-500">{watermark.logoSize}px</span></div>
              <input type="range" min="50" max="800" step="10" value={watermark.logoSize} onChange={event => watermark.setLogoSize(Number(event.target.value))} className="mt-5 w-full accent-red-500" />
              <div className="mt-5 flex flex-wrap items-center justify-between gap-3 border-t border-current/10 pt-4"><label className="flex min-w-0 items-center gap-3 text-sm"><input type="checkbox" checked={watermark.useGpu} onChange={event => watermark.setUseGpu(event.target.checked)} className="h-5 w-5 accent-red-500" /><span><span className="block font-medium">{watermark.useGpu ? 'Kết xuất bằng GPU' : 'Kết xuất bằng CPU'}</span><span className="block max-w-[220px] truncate text-xs opacity-55">{watermark.useGpu ? watermark.gpuName : watermark.cpuName}</span></span></label><select aria-label="Mức hiệu năng" value={watermark.hardwareMode} onChange={event => watermark.setHardwareMode(event.target.value)} className={`h-10 rounded-2xl border px-3 text-xs outline-none ${isDark ? 'border-white/10 bg-white/[0.06]' : 'border-zinc-200 bg-white'}`}><option value="max">Tối đa</option><option value="balanced">Cân bằng</option><option value="low">Tiết kiệm</option></select></div>
            </section>

            <section className={panelClass(isDark)}><div className="flex gap-2"><input readOnly value={watermark.outputFolder || 'Lưu cùng thư mục video nguồn'} className={`min-w-0 flex-1 ${fieldClass(isDark)}`} /><button type="button" onClick={() => void watermark.chooseOutputFolder()} className="mt-2 h-11 shrink-0 rounded-2xl border border-current/10 px-4 text-xs font-semibold transition hover:bg-black/5 dark:hover:bg-white/10">Đổi nơi lưu</button></div></section>
          </div>
        </div>
      </div>

      <footer className="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t border-current/10 pt-4"><p className="min-w-0 text-xs opacity-55">{t('watermarkBatchFooter', { count: watermark.videoPaths.length || 0 })}</p>{watermark.isProcessing ? <div className="flex min-w-[240px] flex-1 items-center gap-3 sm:max-w-[420px]"><div className="min-w-0 flex-1"><p className="truncate text-xs opacity-65">{watermark.progressMessage}</p><div className="mt-2 h-2 overflow-hidden rounded-full bg-black/10 dark:bg-white/10"><div className="h-full rounded-full bg-red-500 transition-all" style={{ width: `${watermark.progressPercent}%` }} /></div></div><span className="text-xs font-semibold text-red-500">{watermark.progressPercent}%</span></div> : <button type="button" disabled={!watermark.videoPaths.length || !watermark.logoPath} onClick={() => void watermark.exportVideo()} className="rounded-2xl bg-red-500 px-7 py-3 text-xs font-semibold text-white shadow-lg shadow-red-500/20 transition hover:-translate-y-0.5 hover:bg-red-600 disabled:cursor-not-allowed disabled:opacity-40">{watermark.videoPaths.length > 1 ? t('watermarkExportBatch', { count: watermark.videoPaths.length }) : t('watermarkExportSingle')}</button>}</footer>
    </div>
  )
}
