// Run only on an isolated GitHub Windows runner against a freshly installed
// v2.0.12. WebView2 debugging is enabled for these test processes only.
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { dirname } from 'node:path'

const executable = process.argv[2]
assert.ok(executable, 'Installed old executable path required')
const hash = () => createHash('sha256').update(readFileSync(executable)).digest('hex')
const before = hash()
const delay = ms => new Promise(resolve => setTimeout(resolve, ms))

async function waitFor(check, timeout, description) {
  const end = Date.now() + timeout
  let lastError
  while (Date.now() < end) {
    try { const result = await check(); if (result) return result } catch (error) { lastError = error }
    await delay(750)
  }
  throw Error(`${description} timed out${lastError ? ': ' + lastError.message : ''}`)
}

const processes = []
function launch(port) {
  const env = { ...process.env }
  delete env.GH_TOKEN
  delete env.GITHUB_TOKEN
  const child = spawn(executable, [], {
    cwd: dirname(executable), stdio: 'ignore', windowsHide: true,
    env: { ...env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port} --remote-debugging-address=127.0.0.1` }
  })
  child.on('error', error => console.error('App launch:', error.message))
  processes.push(child)
  return child
}

async function target(port) {
  return waitFor(async () => {
    const response = await fetch(`http://127.0.0.1:${port}/json/list`, { signal: AbortSignal.timeout(3000) })
    if (!response.ok) return false
    const pages = await response.json()
    return pages.find(p => p.type === 'page' && p.webSocketDebuggerUrl && !p.url.startsWith('devtools:'))?.webSocketDebuggerUrl
  }, 90_000, 'WebView2 DevTools target')
}

async function evaluate(url, expression) {
  const ws = new WebSocket(url)
  try {
    return await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(Error('CDP response timed out')), 15_000)
      const finish = (error, value) => { clearTimeout(timer); error ? reject(error) : resolve(value) }
      ws.addEventListener('open', () => ws.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate',
        params: { expression, returnByValue: true, awaitPromise: true } })), { once: true })
      ws.addEventListener('message', event => {
        const data = JSON.parse(event.data)
        if (data.id !== 1) return
        if (data.error || data.result?.exceptionDetails) finish(Error(data.error?.message || 'Page evaluation failed'))
        else finish(null, data.result?.result?.value)
      })
      ws.addEventListener('error', () => finish(Error('CDP connection failed')), { once: true })
    })
  } finally { ws.close() }
}

async function popup(port) {
  const url = await target(port)
  await waitFor(() => evaluate(url, "Boolean(document.querySelector('dialog[open]')?.innerText.includes('2.0.13'))"),
    90_000, 'Update popup showing v2.0.13')
  return url
}
const untilExit = child => waitFor(() => child.exitCode !== null || child.signalCode !== null, 30_000, 'App process exit')
const click = (url, pattern) => evaluate(url, `(() => { const button = Array.from(document.querySelectorAll('dialog[open] button')).find(b => ${pattern}.test(b.innerText)); if (!button || button.disabled) return false; button.click(); return true; })()`)

try {
  const old = launch(19222)
  const first = await popup(19222)
  assert.equal(await click(first, '/Bỏ qua|Skip for now/i'), true)
  await waitFor(async () => !(await evaluate(first, "Boolean(document.querySelector('dialog[open]'))")), 10_000, 'Skip closes popup')
  await delay(2500)
  assert.equal(await evaluate(first, "Boolean(document.querySelector('dialog[open]'))"), false)
  console.log('PASS: v2.0.12 detected release 2.0.13 and Skip closed the popup for the session.')
  old.kill()
  await untilExit(old)

  const restarted = launch(19223)
  const second = await popup(19223)
  console.log('PASS: popup returned on the next startup.')
  assert.equal(await click(second, '/Cập nhật ngay|Update now/i'), true)
  console.log('Clicked the real in-app Update button. Waiting for verified download and installer.')
  await waitFor(async () => {
    if (restarted.exitCode !== null || restarted.signalCode !== null) return true
    const error = await evaluate(second, "document.querySelector('dialog[open] [role=alert]')?.innerText || ''").catch(() => '')
    if (error) { console.error('Updater UI error:', error); throw Error(error) }
    return false
  }, 240_000, 'v2.0.12 exits after downloading')
  await waitFor(() => hash() !== before, 240_000, 'Installed executable replaced by the updater')
  console.log('PASS: updater replaced the installed executable.')
  // Wait for the installer to finish writing dependent resources before probing.
  await delay(12_000)
  launch(19224)
  const updated = await target(19224)
  const info = await waitFor(async () => {
    const result = await evaluate(updated, "(async()=>await window.__TAURI__.core.invoke('check_for_updates'))()")
    return result?.currentVersion === '2.0.13' && result?.hasUpdate === false ? result : false
  }, 90_000, 'Updated binary reports v2.0.13 and no update')
  assert.equal(info.currentVersion, '2.0.13')
  console.log('PASS: actual installed app is v2.0.13 and reports no newer release.')
} finally {
  for (const child of processes) if (child.exitCode === null && child.signalCode === null) child.kill()
}
