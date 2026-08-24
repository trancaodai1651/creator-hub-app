/* eslint-disable */
import { useState, useEffect } from 'react'
import { tauriApi } from '../utils/tauriAdapter'

export function useCleaner(t: any, setCustomModal: any, activeTab: string) {
  const [junkList, setJunkList] = useState<any[]>([])
  const [selectedJunkIds, setSelectedJunkIds] = useState<string[]>([])
  const [softwareList, setSoftwareList] = useState<any[]>([])
  const [securityWarnings, setSecurityWarnings] = useState<any[]>([])
  const [scanSummary, setScanSummary] = useState<any>({ platform: '', architecture: '', totalBytes: 0, cleanupItems: 0, softwareCount: 0, warningCount: 0 })
  const [isScanningJunk, setIsScanningJunk] = useState(false)

  const handleScanJunkFiles = async () => {
    setIsScanningJunk(true)
    try {
      const data: any = await tauriApi.invoke('scan-system-junk') // 🚀
      if (data && Array.isArray(data)) {
        setJunkList(data)
        setSelectedJunkIds([])
      } else if (data) {
        setJunkList(Array.isArray(data.items) ? data.items : [])
        setSoftwareList(Array.isArray(data.software) ? data.software : [])
        setSecurityWarnings(Array.isArray(data.warnings) ? data.warnings : [])
        setScanSummary({ platform: data.platform || '', architecture: data.architecture || '', ...(data.summary || {}) })
        setSelectedJunkIds([])
      }
    } catch (err) { console.error(err) } finally { setIsScanningJunk(false) }
  }

  useEffect(() => { if (activeTab === 'cleaner') handleScanJunkFiles() }, [activeTab])

  const handleExecuteCleanJunk = async () => {
    if (selectedJunkIds.length === 0) { alert(t('cleanerAlertZero')); return }
    const targets = (junkList || []).filter(j => selectedJunkIds.includes(j.id)).map(j => j.path)
    setIsScanningJunk(true)
    try {
      const response: any = await tauriApi.invoke('execute-system-clean', { targets }) // 🚀
      setCustomModal({ show: true, title: t('cleanerTitle'), message: response.message })
      await handleScanJunkFiles()
    } catch (err: any) { setCustomModal({ show: true, title: "ERROR", message: String(err) }) } 
    finally { setIsScanningJunk(false) }
  }

  const formatBytes = (bytes: number): string => {
    if (!bytes || bytes === 0) return '0 Bytes'
    const k = 1024
    const sizes = ['Bytes', 'KB', 'MB', 'GB', 'TB']
    const i = Math.floor(Math.log(bytes) / Math.log(k))
    return parseFloat((bytes / Math.pow(k, i)).toFixed(2)) + ' ' + sizes[i]
  }

  const totalJunkBytes = (junkList || []).filter((j: any) => selectedJunkIds.includes(j.id)).reduce((acc: number, curr: any) => acc + (curr.size || 0), 0)

  const selectAllJunk = () => setSelectedJunkIds(selectedJunkIds.length === junkList.length ? [] : junkList.map(item => item.id))

  return { junkList, selectedJunkIds, setSelectedJunkIds, softwareList, securityWarnings, scanSummary, selectAllJunk, isScanningJunk, handleScanJunkFiles, handleExecuteCleanJunk, formatBytes, totalJunkBytes }
}
