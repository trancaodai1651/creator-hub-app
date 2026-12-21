import assert from 'node:assert/strict'
import test from 'node:test'
import { analysisBounds, sourceSuggestions, validHighlightWindow } from '../../src/renderer/src/hooks/highlight/types.ts'

test('short mode limits suggestions without clipping the selected interval', () => {
  assert.deepEqual(analysisBounds(30, 90, 60), { minSecs: 30, maxSecs: 60 })
  assert.deepEqual(analysisBounds(90, 120, 30), { minSecs: 30, maxSecs: 30 })
})
test('never exports non-finite, reversed or out-of-source timestamps', () => {
  assert.equal(validHighlightWindow({ startSecs: 1.123456, endSecs: 7.567890, sourceDuration: 8 }), true)
  assert.equal(validHighlightWindow({ startSecs: -1, endSecs: 7 }), false)
  assert.equal(validHighlightWindow({ startSecs: 7, endSecs: 1 }), false)
  assert.equal(validHighlightWindow({ startSecs: 1, endSecs: 9, sourceDuration: 8 }), false)
  assert.equal(validHighlightWindow({ startSecs: 1, endSecs: Infinity }), false)
})
test('uses original source timestamps and does not invent a fallback clip', () => {
  const report = { videoPath: 'source.mp4', durationSecs: 8, fps: 29.97, segments: [
    { startSecs: 1.033367, endSecs: 5.121, id: 'a', score: 0.8 },
    { startSecs: 1, endSecs: 10, id: 'b' }
  ]}
  const suggestions = sourceSuggestions(report, () => 'id')
  assert.equal(suggestions.length, 1)
  assert.equal(suggestions[0].startSecs, 1.033367)
  assert.equal(suggestions[0].endSecs, 5.121)
  assert.deepEqual(sourceSuggestions({ ...report, segments: [] }, () => 'id'), [])
})
