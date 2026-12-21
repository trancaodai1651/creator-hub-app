import test from 'node:test'
import assert from 'node:assert/strict'
import {
  canDownload, filterCollection, mergeImportedTasks, videoKey
} from '../../src/renderer/src/hooks/downloader/collectionQueue.ts'

const item = (id, url, status = 'idle', metadataFailed = false) => ({ id, url, status, metadataFailed })
const video = id => `https://www.youtube.com/watch?v=${id}`

test('canonicalizes YouTube watch, Shorts, livestream and shortened video links', () => {
  for (const url of [
    'https://youtu.be/abcdefghijk?si=share',
    'https://www.youtube.com/watch?v=abcdefghijk&list=PL123',
    'https://m.youtube.com/shorts/abcdefghijk',
    'https://youtube.com/live/abcdefghijk'
  ]) assert.equal(videoKey(url), 'youtube:abcdefghijk')
  assert.equal(videoKey('https://youtube.com.evil.test/watch?v=abcdefghijk'), 'https://youtube.com.evil.test/watch?v=abcdefghijk')
})

test('imports in place, keeps completed downloads, and removes duplicate video IDs', () => {
  const existing = [
    item('completed', 'https://youtu.be/abcdefghijk', 'success'),
    item('import', 'https://youtube.com/@creator', 'fetching'),
    item('later', video('ABCDEFGHIJK'))
  ]
  const result = mergeImportedTasks(existing, 'import', [
    item('dup', video('abcdefghijk')),
    item('first', video('12345678901')),
    item('dup2', 'https://youtube.com/shorts/12345678901'),
    item('second', video('0123456789A'))
  ])
  assert.deepEqual(result.queue.map(task => task.id), ['completed', 'first', 'second', 'later'])
  assert.equal(result.added, 2)
  assert.equal(result.duplicates, 2)
})

test('large queues are not capped at the number rendered per page', () => {
  const imported = Array.from({ length: 3500 }, (_, index) => item(String(index), video(String(index).padStart(11, '0'))))
  const result = mergeImportedTasks([item('import', 'https://youtube.com/@creator', 'fetching')], 'import', imported)
  assert.equal(result.added, 3500)
  assert.equal(result.queue.length, 3500)
  assert.equal(result.duplicates, 0)
})

test('cleared import placeholders do not repopulate the queue', () => {
  const result = mergeImportedTasks([], 'removed', [item('video', video('abcdefghijk'))])
  assert.deepEqual(result.queue, [])
  assert.equal(result.added, 0)
})

test('metadata failures cannot download the parent link; failed downloads are retryable', () => {
  assert.equal(canDownload(item('1', 'https://youtube.com/@creator', 'error', true)), false)
  assert.equal(canDownload(item('2', video('abcdefghijk'), 'error')), true)
  assert.equal(canDownload(item('3', video('abcdefghijk'), 'success')), false)
  assert.equal(canDownload(item('4', video('abcdefghijk'), 'fetching')), false)
  assert.equal(canDownload(item('5', video('abcdefghijk'))), true)
})

test('filters mixed collections by the three explicit download scopes', () => {
  const entries = [
    { id: 'r1', videoKind: 'regular' },
    { id: 's1', videoKind: 'shorts' },
    { id: 'r2', videoKind: 'regular' },
    { id: 'u1', videoKind: 'unknown' },
    { id: 'u2' }
  ]
  const all = filterCollection(entries, 'all')
  assert.deepEqual(all.entries.map(e => e.id), ['r1', 's1', 'r2', 'u1', 'u2'])
  assert.deepEqual([all.regular, all.shorts, all.unknown, all.filtered], [2, 1, 2, 0])
  const regular = filterCollection(entries, 'regular')
  assert.deepEqual(regular.entries.map(e => e.id), ['r1', 'r2'])
  assert.equal(regular.filtered, 3)
  const shorts = filterCollection(entries, 'shorts')
  assert.deepEqual(shorts.entries.map(e => e.id), ['s1'])
  assert.equal(shorts.filtered, 4)
})

test('selecting Shorts without classified Shorts queues no videos', () => {
  const result = filterCollection([{ videoKind: 'regular' }, { videoKind: 'unknown' }], 'shorts')
  assert.equal(result.entries.length, 0)
  assert.equal(result.filtered, 2)
})
