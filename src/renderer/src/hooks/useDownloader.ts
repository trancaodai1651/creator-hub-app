/* eslint-disable */
import { useState, useEffect, useRef } from 'react'
import { tauriApi } from '../utils/tauriAdapter'
import { accountService } from '../utils/accountService'
import type { HubSession } from '../types/auth'
import { applyOriginalTitleResults, canDownload, filterCollection, mergeImportedTasks, normalizeVideoKind, pendingTitleIds, youtubeVideoId } from './downloader/collectionQueue'
import type { DownloadScope, OriginalTitleResult, OriginalTitleStatus, VideoKind } from './downloader/collectionQueue'

export interface DownloadTask {
  id: string; url: string; title: string; thumbnail: string;
  status: 'idle' | 'fetching' | 'downloading' | 'success' | 'error';
  percent: number; msgKey: string;
  startMin: string; startSec: string;
  endMin: string; endSec: string;
  availableResolutions: string[]; selectedResolution: string;
  platform: { name: string, bg: string, text: string };
  isLight: boolean;
  localPath?: string;
  errorMessage?: string;
  metadataFailed?: boolean;
  videoKind?: VideoKind;
  titleStatus?: OriginalTitleStatus;
}

interface ImportSummary {
  name: string; added: number; duplicates: number; skipped: number; incomplete: boolean;
  isYouTube: boolean; scope: DownloadScope;
  regular: number; shorts: number; unknown: number; filtered: number;
}

const getPlatformData = (url: string) => {
  const lowerUrl = url.toLowerCase();
  if (lowerUrl.includes('youtube.com') || lowerUrl.includes('youtu.be')) return { name: 'YouTube', bg: 'bg-red-500/10 dark:bg-red-500/20', text: 'text-red-600 dark:text-red-400' };
  if (lowerUrl.includes('tiktok.com')) return { name: 'TikTok', bg: 'bg-zinc-200 dark:bg-zinc-800', text: 'text-zinc-800 dark:text-white' };
  if (lowerUrl.includes('douyin.com')) return { name: 'Douyin', bg: 'bg-zinc-800 dark:bg-zinc-700', text: 'text-white' };
  if (lowerUrl.includes('bilibili.com')) return { name: 'Bilibili', bg: 'bg-sky-500/10 dark:bg-sky-500/20', text: 'text-sky-600 dark:text-sky-400' };
  if (lowerUrl.includes('facebook.com') || lowerUrl.includes('fb.watch')) return { name: 'Facebook', bg: 'bg-blue-500/10 dark:bg-blue-500/20', text: 'text-blue-600 dark:text-blue-400' };
  if (lowerUrl.includes('instagram.com')) return { name: 'Instagram', bg: 'bg-fuchsia-500/10 dark:bg-fuchsia-500/20', text: 'text-fuchsia-600 dark:text-fuchsia-400' };
  return { name: 'Web Video', bg: 'bg-emerald-500/10 dark:bg-emerald-500/20', text: 'text-emerald-600 dark:text-emerald-400' };
}

const getErrorMessage = (error: unknown) => {
  if (error instanceof Error) return error.message;
  if (typeof error === 'string') return error;
  if (error && typeof error === 'object') {
    const value = error as { message?: unknown; error?: unknown };
    if (typeof value.message === 'string') return value.message;
    if (typeof value.error === 'string') return value.error;
  }
  return String(error || 'Unknown download error');
}

const parseLink = (input: string): string | null => {
  const candidate = input.trim().replace(/^(?=(?:(?:www|m|music)\.)?(?:youtube\.com|youtu\.be)\/)/i, 'https://');
  try {
    const url = new URL(candidate);
    return ['https:', 'http:'].includes(url.protocol) ? url.href : null;
  } catch {
    return null;
  }
}

export function useDownloader(t: any, setCustomModal: any, session: HubSession | null = null) {
  const [queue, setQueueState] = useState<DownloadTask[]>([])
  const [downloadFolder, setDownloadFolder] = useState('')
  const [fastMode, setFastMode] = useState(true)
  const [downloadScope, setDownloadScope] = useState<DownloadScope>('all')
  const [isProcessing, setIsProcessing] = useState(false)
  const [isStopping, setIsStopping] = useState(false)
  const [isImporting, setIsImporting] = useState(false)
  const [isResolvingTitles, setIsResolvingTitles] = useState(false)
  const [importSummary, setImportSummary] = useState<ImportSummary | null>(null)

  const [searchInput, setSearchInput] = useState('');
  const [searchResults, setSearchResults] = useState<any[]>([]);
  const [isSearching, setIsSearching] = useState(false);
  const [showSearchModal, setShowSearchModal] = useState(false);

  const queueRef = useRef<DownloadTask[]>([]);
  const isRunningRef = useRef(false);
  const processingRef = useRef(false);
  const importingRef = useRef(false);
  const titleResolverRef = useRef<Promise<void> | null>(null);

  // Keep snapshots synchronous even when metadata and progress events arrive
  // between renders. All mutations go through this function.
  const setQueue = (update: DownloadTask[] | ((prev: DownloadTask[]) => DownloadTask[])) => {
    queueRef.current = typeof update === 'function' ? update(queueRef.current) : update;
    setQueueState(queueRef.current);
  };

  // Resolve in bounded batches, not thousands of simultaneous requests.
  // Downloads take priority: finish the current title batch, then use the
  // full metadata from the actual video download for any remaining titles.
  const resolveQueueTitles = () => {
    if (processingRef.current || titleResolverRef.current || !pendingTitleIds(queueRef.current).length) return;
    setIsResolvingTitles(true);
    const resolve = async () => {
      while (!processingRef.current) {
        const ids = pendingTitleIds(queueRef.current);
        if (!ids.length) break;
        let titles: OriginalTitleResult[] = [];
        try {
          const result = await tauriApi.invoke<{ titles: OriginalTitleResult[] }>('resolve_youtube_titles', { videoIds: ids });
          if (Array.isArray(result?.titles)) titles = result.titles;
        } catch {
          // Keep failed titles explicit; download can retry metadata later.
        }
        setQueue(prev => applyOriginalTitleResults(prev, ids, titles));
      }
    };
    titleResolverRef.current = resolve().finally(() => {
      titleResolverRef.current = null;
      setIsResolvingTitles(false);
    });
  };

  const retryOriginalTitle = (id: string) => {
    if (processingRef.current) return;
    setQueue(prev => prev.map(task => task.id === id && task.titleStatus === 'unavailable' && youtubeVideoId(task.url)
      ? { ...task, titleStatus: 'pending', title: task.url } : task));
    resolveQueueTitles();
  };

  useEffect(() => {
    let disposed = false;
    let unlistenFn: (() => void) | undefined;
    const setupListener = async () => {
      try {
        const unlisten = await tauriApi.on('download-progress', (data: { id: string, msgKey: string, percent: number, title?: string | null }) => {
          setQueue(prev => prev.map(task => task.id === data.id && task.status === 'downloading' ? {
            ...task, percent: data.percent, msgKey: data.msgKey,
            ...(typeof data.title === 'string' && data.title.trim() ? { title: data.title, titleStatus: 'resolved' as const } : {})
          } : task))
        })
        if (disposed) unlisten(); else unlistenFn = unlisten;
      } catch {
        // The browser preview has no native event bridge.
      }
    }
    setupListener();
    return () => { disposed = true; unlistenFn?.(); }
  }, [])

  const handleSearch = async (overrideInput?: string) => {
    const query = (overrideInput ?? searchInput).trim();
    if (!query || importingRef.current || processingRef.current || isSearching) return;
    const link = parseLink(query);
    if (link) {
      setSearchInput('');
      await addVideoToQueue(link);
      return;
    }

    setIsSearching(true);
    setShowSearchModal(true);
    setSearchResults([]);
    try {
      const res: any = await tauriApi.invoke('search_video', { keyword: query, limit: 10 });
      if (res?.success) {
        setSearchResults(res.results || []);
      } else {
        setCustomModal({ show: true, title: t('dlSearchError'), message: res?.message || res?.error || 'Search failed' });
        setShowSearchModal(false);
      }
    } catch (err) {
      setCustomModal({ show: true, title: t('dlSearchError'), message: getErrorMessage(err) });
      setShowSearchModal(false);
    } finally {
      setIsSearching(false);
    }
  }

  const addVideoToQueue = async (targetUrl: string, replaceId?: string) => {
    if (importingRef.current || processingRef.current) return;
    const link = parseLink(targetUrl);
    if (!link) {
      setCustomModal({ show: true, title: t('dlImportError'), message: t('dlInvalidLink') });
      return;
    }
    importingRef.current = true;
    setIsImporting(true);
    setImportSummary(null);
    const tempId = replaceId ?? crypto.randomUUID();
    void accountService.track(session, { feature: 'downloader', action: 'queue_add', link })
    const makeTask = (id: string, url: string, title: string, thumbnail = '', availableResolutions = ['best'], videoKind?: VideoKind, titleStatus?: OriginalTitleStatus): DownloadTask => ({
      id, url, title, thumbnail, status: 'idle', percent: 0, msgKey: 'dlStatusIdle',
      startMin: '', startSec: '', endMin: '', endSec: '',
      availableResolutions, selectedResolution: 'best', platform: getPlatformData(url), isLight: fastMode, videoKind, titleStatus
    });
    const placeholder: DownloadTask = {
      ...makeTask(tempId, link, t('dlImportScanning')),
      status: 'fetching', msgKey: 'dlStatusFetching'
    };
    setQueue(prev => replaceId && prev.some(task => task.id === replaceId)
      ? prev.map(task => task.id === replaceId ? placeholder : task)
      : [...prev, placeholder]);

    try {
      const info: any = await tauriApi.invoke('get_video_info', { url: link });
      if (!queueRef.current.some(task => task.id === tempId)) return;
      if (!info?.success) throw new Error(info?.message || info?.error || 'yt-dlp returned no video metadata');
      if (info.isPlaylist) {
        if (!Array.isArray(info.entries)) throw new Error('Invalid collection metadata');
        const validEntries: any[] = info.entries.filter((entry: any) => typeof entry?.url === 'string' && parseLink(entry.url));
        const isYouTube = info.isYouTubeCollection === true;
        const scope = isYouTube ? downloadScope : 'all';
        const selection = filterCollection(validEntries, scope);
        const playlistTasks: DownloadTask[] = selection.entries.map((entry: any) => {
          const youtube = Boolean(youtubeVideoId(entry.url));
          // Flat YouTube titles are never displayed as original, regardless
          // of language or spelling. Resolve each selected video by ID.
          return makeTask(crypto.randomUUID(), entry.url, youtube ? entry.url : (entry.title || entry.url),
            entry.thumbnail || '', entry.availableResolutions || ['best'], isYouTube ? normalizeVideoKind(entry.videoKind) : undefined,
            youtube ? 'pending' : undefined);
        });
        const result = mergeImportedTasks(queueRef.current, tempId, playlistTasks);
        setQueue(result.queue);
        const summary = {
          name: info.playlistName || link,
          added: result.added,
          duplicates: (Number(info.duplicates) || 0) + result.duplicates,
          skipped: (Number(info.skipped) || 0) + info.entries.length - validEntries.length,
          incomplete: Boolean(info.incomplete),
          isYouTube, scope,
          regular: selection.regular, shorts: selection.shorts, unknown: selection.unknown, filtered: selection.filtered
        };
        setImportSummary(summary);
      } else {
        const youtube = Boolean(youtubeVideoId(link));
        setQueue(prev => prev.map(task => task.id === tempId
          ? { ...task, status: 'idle', msgKey: 'dlStatusIdle', title: youtube && info.titleResolved !== true ? link : (info.title || link),
              thumbnail: info.thumbnail || '', availableResolutions: info.availableResolutions || ['best'],
              videoKind: task.platform.name === 'YouTube' ? normalizeVideoKind(info.videoKind) : undefined,
              titleStatus: youtube ? (info.titleResolved === true ? 'resolved' : 'pending') : undefined }
          : task));
      }
    } catch (error) {
      setQueue(prev => prev.map(task => task.id === tempId ? {
        ...task, title: link, status: 'error', msgKey: 'dl_msg_error',
        metadataFailed: true, errorMessage: getErrorMessage(error)
      } : task));
    } finally {
      importingRef.current = false;
      setIsImporting(false);
      resolveQueueTitles();
    }
  }

  const handleAddFromClipboard = async () => {
    if (importingRef.current || processingRef.current) return;
    try {
      const text = await navigator.clipboard.readText();
      if (!parseLink(text)) {
        setCustomModal({ show: true, title: t('dlImportError'), message: t('dlInvalidLink') });
        return;
      }
      await addVideoToQueue(text);
    } catch (err) {
      setCustomModal({ show: true, title: t('dlImportError'), message: getErrorMessage(err) });
    }
  }

  const toggleGlobalFastMode = (val: boolean) => { setFastMode(val); }
  const setTaskResolution = (id: string, res: string) => { setQueue(prev => prev.map(t => t.id === id ? { ...t, selectedResolution: res } : t)) }
  const setTaskStartMin = (id: string, val: string) => { setQueue(prev => prev.map(t => t.id === id ? { ...t, startMin: val } : t)) }
  const setTaskStartSec = (id: string, val: string) => { setQueue(prev => prev.map(t => t.id === id ? { ...t, startSec: val } : t)) }
  const setTaskEndMin = (id: string, val: string) => { setQueue(prev => prev.map(t => t.id === id ? { ...t, endMin: val } : t)) }
  const setTaskEndSec = (id: string, val: string) => { setQueue(prev => prev.map(t => t.id === id ? { ...t, endSec: val } : t)) }
  const setTaskIsLight = (id: string, val: boolean) => { setQueue(prev => prev.map(t => t.id === id ? { ...t, isLight: val } : t)) }

  const removeTask = (id: string) => { if (!processingRef.current) setQueue(prev => prev.filter(t => t.id !== id)) }

  const handleClearQueue = () => {
    if (processingRef.current || queueRef.current.length === 0) return;
    if (window.confirm(t('dlConfirmClear'))) {
      setQueue([]);
      setImportSummary(null);
    }
  }

  const handleStartBatch = async () => {
    if (processingRef.current || importingRef.current) return;
    const taskIdsToRun = queueRef.current.filter(canDownload).map(task => task.id);
    if (taskIdsToRun.length === 0) return;
    processingRef.current = true;
    isRunningRef.current = true;
    setIsProcessing(true);
    setIsStopping(false);
    let successCount = 0;
    let totalTasksRun = 0;
    const failureMessages: string[] = [];

    try {
      // Avoid overlapping the bounded title scan with the actual download.
      await titleResolverRef.current;
      for (const taskId of taskIdsToRun) {
        if (!isRunningRef.current) break;
        const nextTask = queueRef.current.find(task => task.id === taskId);
        if (!nextTask || !canDownload(nextTask)) continue;

        totalTasksRun++;
        void accountService.track(session, { feature: 'downloader', action: 'download_start', resource: nextTask.title, link: nextTask.url, metadata: { resolution: nextTask.selectedResolution, fastMode: nextTask.isLight } })
        setQueue(prev => prev.map(t => t.id === nextTask.id ? { ...t, status: 'downloading', percent: 0, msgKey: 'dl_msg_starting', errorMessage: undefined } : t));

        const startString = nextTask.startMin || nextTask.startSec ? `${nextTask.startMin || '00'}:${nextTask.startSec || '00'}` : '';
        const endString = nextTask.endMin || nextTask.endSec ? `${nextTask.endMin || '00'}:${nextTask.endSec || '00'}` : '';

        try {
          const res: any = await tauriApi.invoke('download_video', {
            id: nextTask.id, url: nextTask.url, saveDir: downloadFolder,
            isLight: nextTask.isLight, resolution: nextTask.selectedResolution,
            startTime: startString, endTime: endString, useGpu: true,
            verifiedTitle: nextTask.titleStatus === 'resolved' ? nextTask.title : null
          });
          if (!res?.success) throw new Error(res?.message || res?.error || 'Download failed');
          successCount++;
          const originalTitle = typeof res.title === 'string' && res.title.trim() ? res.title : null;
          void accountService.track(session, { feature: 'downloader', action: 'download_success', resource: originalTitle || nextTask.title, link: nextTask.url, metadata: { path: res.path, resolution: nextTask.selectedResolution } })
          setQueue(prev => prev.map(t => t.id === nextTask.id ? {
            ...t, status: 'success', percent: 100, msgKey: 'dlStatusSuccess', localPath: res.path,
            title: originalTitle || t.title,
            titleStatus: originalTitle ? 'resolved' : (t.titleStatus === 'pending' ? 'unavailable' : t.titleStatus)
          } : t))
        } catch (err) {
          const errorMessage = getErrorMessage(err);
          failureMessages.push(`${nextTask.title}: ${errorMessage}`);
          void accountService.track(session, { feature: 'downloader', action: 'download_error', resource: nextTask.title, link: nextTask.url, metadata: { error: errorMessage } })
          setQueue(prev => prev.map(t => t.id === nextTask.id ? { ...t, status: 'error', msgKey: 'dl_msg_error', errorMessage } : t))
        }
      }
    } finally {
      processingRef.current = false;
      isRunningRef.current = false;
      setIsProcessing(false);
      setIsStopping(false);
      resolveQueueTitles();
    }

    if (totalTasksRun > 0) {
      const summary = t('dlBatchSummary', { success: successCount, total: totalTasksRun });
      setCustomModal({
        show: true, title: t('dlBatchDone'),
        message: failureMessages.length > 0 ? `${summary}\n\n${failureMessages.join('\n')}` : summary
      });
    }
  }

  // Do not allow a second batch while the current native download is finishing.
  const handleCancelQueue = () => {
    isRunningRef.current = false;
    setIsStopping(true);
  }

  const handlePlayVideo = async (localPath: string) => {
    if (!localPath) return;
    try {
      await tauriApi.invoke('open_video_native', { path: localPath });
    } catch (err) {
      alert(String(err));
    }
  }

  return {
    queue, downloadFolder, setDownloadFolder, fastMode, toggleGlobalFastMode,
    downloadScope, setDownloadScope,
    isProcessing, isStopping, isImporting, isResolvingTitles, importSummary, retryOriginalTitle,
    canStartBatch: !isImporting && !isProcessing && queue.some(canDownload),
    searchInput, setSearchInput, searchResults, isSearching, showSearchModal, setShowSearchModal,
    handlePlayVideo, handleCancelQueue, handleStartBatch, removeTask,
    handleSearch, handleAddFromClipboard, addVideoToQueue, handleClearQueue,
    setTaskResolution, setTaskStartMin, setTaskStartSec, setTaskEndMin, setTaskEndSec, setTaskIsLight, setInputUrl: setSearchInput
  }
}
