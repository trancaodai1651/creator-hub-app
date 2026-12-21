interface QueueItem {
  id: string
  url: string
  status: string
  metadataFailed?: boolean
}

export type VideoKind = 'regular' | 'shorts' | 'unknown'
export type DownloadScope = 'all' | 'regular' | 'shorts'

export function normalizeVideoKind(value: unknown): VideoKind {
  return value === 'regular' || value === 'shorts' ? value : 'unknown'
}

/** Scope applies to the new collection only. Unknown types are never guessed. */
export function filterCollection<T extends { videoKind?: unknown }>(
  entries: T[], scope: DownloadScope
): { entries: T[]; regular: number; shorts: number; unknown: number; filtered: number } {
  const counts = { regular: 0, shorts: 0, unknown: 0 }
  const selected: T[] = []
  for (const entry of entries) {
    const kind = normalizeVideoKind(entry.videoKind)
    counts[kind]++
    if (scope === 'all' || kind === scope) selected.push(entry)
  }
  return { entries: selected, ...counts, filtered: entries.length - selected.length }
}

const youtubeHosts = new Set([
  'youtube.com', 'www.youtube.com', 'm.youtube.com', 'music.youtube.com',
  'youtu.be', 'www.youtu.be'
])

export function videoKey(link: string): string {
  try {
    const url = new URL(link.trim())
    if (youtubeHosts.has(url.hostname)) {
      const [first, second] = url.pathname.split('/').filter(Boolean)
      const id = url.hostname.endsWith('youtu.be') ? first
        : first === 'watch' ? url.searchParams.get('v')
        : ['shorts', 'live', 'embed', 'v'].includes(first) ? second : null
      if (id && /^[A-Za-z0-9_-]{11}$/.test(id)) return `youtube:${id}`
    }
  } catch {
    // Other supported platforms can still be compared by their original URL.
  }
  return link.trim()
}

export type OriginalTitleStatus = 'pending' | 'resolved' | 'unavailable'

interface TitleTask {
  url: string
  title: string
  thumbnail: string
  titleStatus?: OriginalTitleStatus
}

export interface OriginalTitleResult {
  id: string
  title: string
  thumbnail?: string
}

export function youtubeVideoId(url: string): string | null {
  const key = videoKey(url)
  const match = /^youtube:([A-Za-z0-9_-]{11})$/.exec(key)
  return match?.[1] ?? null
}

export function pendingTitleIds(queue: TitleTask[], limit = 8): string[] {
  const ids = new Set<string>()
  for (const task of queue) {
    if (task.titleStatus !== 'pending') continue
    const id = youtubeVideoId(task.url)
    if (id) ids.add(id)
    if (ids.size >= limit) break
  }
  return [...ids]
}

/** Match full metadata by stable ID; removed or completed tasks stay untouched. */
export function applyOriginalTitleResults<T extends TitleTask>(
  queue: T[], requested: string[], results: OriginalTitleResult[]
): T[] {
  const pendingIds = new Set(requested)
  const resolved = new Map(results
    .filter(result => pendingIds.has(result.id) && typeof result.title === 'string' && result.title.trim())
    .map(result => [result.id, result]))
  return queue.map(task => {
    const id = youtubeVideoId(task.url)
    if (task.titleStatus !== 'pending' || !id || !pendingIds.has(id)) return task
    const original = resolved.get(id)
    return original
      ? { ...task, title: original.title, titleStatus: 'resolved', thumbnail: original.thumbnail || task.thumbnail }
      : { ...task, title: task.url, titleStatus: 'unavailable' }
  })
}

export function canDownload(item: QueueItem): boolean {
  return !item.metadataFailed && (item.status === 'idle' || item.status === 'error')
}

/** Replace the import placeholder in place and deduplicate against the whole queue. */
export function mergeImportedTasks<T extends QueueItem>(
  queue: T[], placeholderId: string, imported: T[]
): { queue: T[]; added: number; duplicates: number } {
  const position = queue.findIndex(item => item.id === placeholderId)
  if (position < 0) return { queue, added: 0, duplicates: 0 }

  const seen = new Set(queue
    .filter(item => item.id !== placeholderId && item.status !== 'fetching' && !item.metadataFailed)
    .map(item => videoKey(item.url)))
  const unique: T[] = []
  let duplicates = 0
  for (const item of imported) {
    const key = videoKey(item.url)
    if (seen.has(key)) {
      duplicates++
      continue
    }
    seen.add(key)
    unique.push(item)
  }
  return {
    queue: [...queue.slice(0, position), ...unique, ...queue.slice(position + 1)],
    added: unique.length,
    duplicates
  }
}
