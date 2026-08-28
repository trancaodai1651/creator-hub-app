/* eslint-disable */
import React from 'react'

const bytes = (value: number) => {
  if (!value) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let size = value
  let index = 0
  while (size >= 1024 && index < units.length - 1) { size /= 1024; index += 1 }
  return `${size.toFixed(size >= 10 || index === 0 ? 0 : 1)} ${units[index]}`
}

export const CleanerTab: React.FC<{ clean: any, t: any, colors: any, isDark: boolean }> = ({ clean, t, isDark }) => {
  const allSelected = clean.junkList.length > 0 && clean.selectedJunkIds.length === clean.junkList.length
  const surface = isDark ? 'border-white/10 bg-white/[0.05]' : 'border-zinc-200 bg-white'
  const muted = isDark ? 'text-slate-300/70' : 'text-slate-500'

  return (
    <div className="flex min-h-0 w-full flex-1 flex-col gap-4 overflow-y-auto p-4 sm:p-5">
      <header className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <p className="text-[11px] font-semibold uppercase tracking-[0.14em] text-blue-500">Công cụ hệ thống</p>
          <h1 className="mt-1 text-2xl font-semibold sm:text-3xl">Dọn rác hệ thống</h1>
          <p className={`mt-1 max-w-3xl text-sm ${muted}`}>Quét cache và tệp tạm theo đúng nền tảng Windows, macOS Intel, Apple Silicon và Linux. Phần mềm đáng nghi chỉ được cảnh báo để bạn tự xác minh.</p>
        </div>
        <div className="flex flex-wrap items-center gap-2"><div className={`rounded-full border px-3 py-2 text-xs ${surface}`}>Nền tảng: <strong>{clean.scanSummary.platform || 'đang nhận diện'}{clean.scanSummary.architecture ? ` · ${clean.scanSummary.architecture}` : ''}</strong></div><button type="button" onClick={() => void clean.handleExecuteCleanJunk()} disabled={clean.isScanningJunk || clean.selectedJunkIds.length === 0} className="rounded-full bg-blue-500 px-4 py-2.5 text-xs font-semibold text-white shadow-lg shadow-blue-500/20 transition hover:bg-blue-600 disabled:cursor-not-allowed disabled:opacity-40">{t('cleanerCleanSelected')}</button></div>
      </header>

      <div className="grid gap-3 sm:grid-cols-3">
        <div className={`rounded-2xl border p-4 ${surface}`}><p className={`text-xs ${muted}`}>Có thể dọn</p><p className="mt-1 text-xl font-semibold text-blue-500">{bytes(clean.scanSummary.totalBytes || clean.totalJunkBytes)}</p></div>
        <div className={`rounded-2xl border p-4 ${surface}`}><p className={`text-xs ${muted}`}>Vùng cache</p><p className="mt-1 text-xl font-semibold">{clean.scanSummary.cleanupItems || clean.junkList.length}</p></div>
        <div className={`rounded-2xl border p-4 ${surface}`}><p className={`text-xs ${muted}`}>Cảnh báo cần xem</p><p className="mt-1 text-xl font-semibold text-amber-500">{clean.scanSummary.warningCount || clean.securityWarnings.length}</p></div>
      </div>

      <section className={`rounded-3xl border p-4 sm:p-5 ${surface}`}>
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-current/10 pb-4">
          <div><h2 className="text-base font-semibold">Vùng dữ liệu có thể dọn</h2><p className={`mt-1 text-xs ${muted}`}>Chỉ các vùng cache/tạm đã xác định. Không tự động xóa ứng dụng, tài liệu hay thư mục hệ thống.</p></div>
          <div className="flex flex-wrap gap-2"><button type="button" onClick={clean.handleScanJunkFiles} disabled={clean.isScanningJunk} className="rounded-2xl border border-current/10 px-4 py-2.5 text-xs font-semibold transition hover:bg-current/5 disabled:cursor-wait disabled:opacity-50">{clean.isScanningJunk ? 'ĐANG QUÉT...' : 'QUÉT LẠI'}</button><button type="button" onClick={clean.selectAllJunk} disabled={clean.junkList.length === 0 || clean.isScanningJunk} className="rounded-2xl border border-blue-500/20 px-4 py-2.5 text-xs font-semibold text-blue-500 transition hover:bg-blue-500/5 disabled:opacity-40">{allSelected ? 'BỎ CHỌN TẤT CẢ' : 'CHỌN TẤT CẢ'}</button></div>
        </div>
        <div className="mt-4 space-y-2">
          {clean.isScanningJunk && clean.junkList.length === 0 && <div className={`rounded-2xl border border-dashed p-10 text-center text-sm ${muted}`}>Đang quét cache, tệp tạm và danh sách phần mềm...</div>}
          {!clean.isScanningJunk && clean.junkList.length === 0 && <div className={`rounded-2xl border border-dashed p-10 text-center text-sm ${muted}`}>Không tìm thấy vùng cache có dữ liệu cần dọn.</div>}
          {clean.junkList.map((junk: any) => {
            const checked = clean.selectedJunkIds.includes(junk.id)
            return <label key={junk.id} className={`flex cursor-pointer flex-wrap items-center gap-3 rounded-2xl border p-4 transition ${checked ? 'border-blue-500/30 bg-blue-500/5' : 'border-current/10 hover:bg-current/5'}`}><input type="checkbox" checked={checked} onChange={() => clean.setSelectedJunkIds(checked ? clean.selectedJunkIds.filter((id: string) => id !== junk.id) : [...clean.selectedJunkIds, junk.id])} className="h-4 w-4 accent-blue-500" /><span className="min-w-0 flex-1"><strong className="block text-sm">{junk.name}</strong><span className={`mt-1 block text-xs ${muted}`}>{junk.desc}</span><span className={`mt-1 block truncate font-mono text-[10px] ${muted}`}>{junk.path}</span></span><span className="text-sm font-semibold text-blue-500">{bytes(junk.size)}</span></label>
          })}
        </div>
        <div className="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-current/10 pt-4"><p className={`text-xs ${muted}`}>Đã chọn {clean.selectedJunkIds.length}/{clean.junkList.length} vùng.</p><button type="button" onClick={clean.handleExecuteCleanJunk} disabled={clean.isScanningJunk || clean.selectedJunkIds.length === 0} className="rounded-2xl bg-blue-500 px-5 py-3 text-xs font-semibold text-white shadow-lg shadow-blue-500/20 transition hover:-translate-y-0.5 hover:bg-blue-600 disabled:cursor-not-allowed disabled:opacity-40">DỌN VÙNG ĐÃ CHỌN</button></div>
      </section>

      <section className={`rounded-3xl border p-4 sm:p-5 ${surface}`}>
        <div className="border-b border-current/10 pb-4"><h2 className="text-base font-semibold">Cảnh báo bảo mật</h2><p className={`mt-1 text-xs ${muted}`}>Đây là tín hiệu cần kiểm tra, không phải kết luận phần mềm độc hại. Ứng dụng không tự xóa hoặc vô hiệu hóa các mục này.</p></div>
        <div className="mt-4 space-y-2">{clean.securityWarnings.length === 0 ? <p className={`rounded-2xl border border-dashed p-6 text-center text-sm ${muted}`}>Chưa phát hiện mục tự khởi động hoặc phần mềm cần xem xét.</p> : clean.securityWarnings.map((warning: any) => <article key={warning.id} className="rounded-2xl border border-amber-500/25 bg-amber-500/5 p-4"><div className="flex flex-wrap items-center justify-between gap-2"><strong className="text-sm text-amber-600">{warning.name}</strong><span className="rounded-full bg-amber-500/10 px-2 py-1 text-[10px] font-semibold uppercase text-amber-600">{warning.severity}</span></div><p className={`mt-2 text-xs ${muted}`}>{warning.reason}</p><p className={`mt-2 truncate font-mono text-[10px] ${muted}`}>{warning.path}</p><p className="mt-2 text-xs font-medium text-amber-700">{warning.action}</p></article>)}</div>
      </section>

      <section className={`rounded-3xl border p-4 sm:p-5 ${surface}`}>
        <div className="border-b border-current/10 pb-4"><h2 className="text-base font-semibold">Phần mềm đã cài</h2><p className={`mt-1 text-xs ${muted}`}>Danh sách được đọc từ trình quản lý ứng dụng của Windows hoặc thư mục ứng dụng macOS. Không gỡ ứng dụng tại màn hình này.</p></div>
        <div className="mt-4 grid gap-2 md:grid-cols-2">{clean.softwareList.length === 0 ? <p className={`rounded-2xl border border-dashed p-6 text-center text-sm ${muted}`}>Chưa đọc được danh sách phần mềm.</p> : clean.softwareList.map((software: any, index: number) => <div key={`${software.path}-${index}`} className="rounded-2xl border border-current/10 p-3"><div className="flex items-center justify-between gap-2"><strong className="truncate text-sm">{software.name}</strong><span className={`shrink-0 text-[10px] font-semibold ${software.risk === 'cần kiểm tra' ? 'text-amber-600' : 'text-emerald-600'}`}>{software.risk}</span></div><p className={`mt-1 truncate text-xs ${muted}`}>{software.publisher}{software.version ? ` · ${software.version}` : ''}</p><p className={`mt-1 truncate font-mono text-[10px] ${muted}`}>{software.path || 'Không có đường dẫn cài đặt'}</p></div>)}</div>
      </section>
    </div>
  )
}
