import assert from 'node:assert/strict'
import test from 'node:test'
import { visibleUpdate } from '../../src/renderer/src/hooks/updates/updateState.ts'

const release = {
  hasUpdate: true, currentVersion: '2.0.11', latestVersion: '2.0.12',
  releaseUrl: 'https://github.com/trancaodai1651/creator-hub-app/releases/tag/v2.0.12',
  releaseNotes: null, canInstall: true, size: 111565885
}

test('startup shows a newer stable release with an install action', () => {
  assert.equal(visibleUpdate(release, false)?.version, '2.0.12')
  assert.equal(visibleUpdate(release, false)?.canInstall, true)
})
test('skip suppresses repeated checks for current session, but not next startup', () => {
  assert.equal(visibleUpdate(release, true), null)
  assert.equal(visibleUpdate({...release, latestVersion: '2.0.13'}, true), null)
  assert.equal(visibleUpdate(release, false)?.version, '2.0.12')
})
test('already current and missing release do not show a modal', () => {
  assert.equal(visibleUpdate({...release, hasUpdate: false}, false), null)
  assert.equal(visibleUpdate(undefined, false), null)
})
test('unsupported or unverified installers offer a manual release only', () => {
  assert.equal(visibleUpdate({...release, canInstall: false}, false)?.canInstall, false)
  assert.equal(visibleUpdate({...release, releaseUrl: null}, false), null)
})
