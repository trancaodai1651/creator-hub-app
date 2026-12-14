import type { AccessCodeRecord, ActivityRecord, HubPermission, HubSession } from '../types/auth'

const API_URL = String(import.meta.env.VITE_HUB_API_URL || '').trim().replace(/\/+$/, '')
const SESSION_KEY = 'creator_hub_session'
const LOCAL_STATE_KEY = 'creator_hub_local_auth_v1'
const USER_PERMISSIONS: HubPermission[] = ['download', 'joiner', 'short_export', 'tts']

interface LocalAdmin {
  username: string
  passwordHash: string
}

interface LocalState {
  admin?: LocalAdmin
  accessCodes: AccessCodeRecord[]
  activity: ActivityRecord[]
}

const sanitizePermissions = (permissions: HubPermission[] = []) =>
  Array.from(new Set(permissions.filter(permission => USER_PERMISSIONS.includes(permission))))

const writeLocalState = (state: LocalState) => {
  localStorage.setItem(LOCAL_STATE_KEY, JSON.stringify(state))
}

const readLocalState = (): LocalState => {
  try {
    const parsed = JSON.parse(localStorage.getItem(LOCAL_STATE_KEY) || '{}')
    return {
      admin: parsed.admin,
      accessCodes: Array.isArray(parsed.accessCodes) ? parsed.accessCodes : [],
      activity: Array.isArray(parsed.activity) ? parsed.activity : []
    }
  } catch {
    return { accessCodes: [], activity: [] }
  }
}

const makeToken = () => `local-${crypto.randomUUID()}`

const hashText = async (value: string) => {
  const bytes = new TextEncoder().encode(value)
  const digest = await crypto.subtle.digest('SHA-256', bytes)
  return Array.from(new Uint8Array(digest)).map(byte => byte.toString(16).padStart(2, '0')).join('')
}

export class HubRequestError extends Error {
  constructor(message: string, public readonly status?: number, public readonly retryable = false) {
    super(message)
    this.name = 'HubRequestError'
  }
}

const requestOnce = async <T>(path: string, options: RequestInit, token?: string): Promise<T> => {
  const headers = new Headers(options.headers)
  headers.set('Accept', 'application/json')
  if (options.body) headers.set('Content-Type', 'application/json')
  if (token) headers.set('Authorization', `Bearer ${token}`)
  const controller = new AbortController()
  const timer = setTimeout(() => controller.abort(), 8000)
  try {
    const response = await fetch(`${API_URL}${path}`, { ...options, headers, signal: controller.signal })
    const body = await response.json().catch(() => null)
    if (!response.ok) {
      const message = body?.message || body?.error || `Creator Hub API returned HTTP ${response.status}.`
      throw new HubRequestError(message, response.status, [502, 503, 504].includes(response.status))
    }
    if (!body || typeof body !== 'object') {
      if (controller.signal.aborted) throw new HubRequestError('Creator Hub API timed out.', undefined, true)
      throw new HubRequestError('Creator Hub API returned invalid data.')
    }
    return body as T
  } catch (error) {
    if (error instanceof HubRequestError) throw error
    const message = controller.signal.aborted ? 'Creator Hub API timed out.' : 'Could not reach the Creator Hub API.'
    throw new HubRequestError(message, undefined, true)
  } finally {
    clearTimeout(timer)
  }
}

const request = async <T>(path: string, options: RequestInit = {}, token?: string): Promise<T> => {
  try {
    return await requestOnce<T>(path, options, token)
  } catch (error) {
    if ((options.method ?? 'GET') !== 'GET' || !(error instanceof HubRequestError && error.retryable)) throw error
    await new Promise(resolve => setTimeout(resolve, 400))
    return requestOnce<T>(path, options, token)
  }
}

export const accountService = {
  isRemoteConfigured: Boolean(API_URL),
  hasLocalAdmin: () => Boolean(readLocalState().admin),
  getSession: (): HubSession | null => {
    try {
      const session = JSON.parse(localStorage.getItem(SESSION_KEY) || 'null') as HubSession | null
      if (!session || typeof session.token !== 'string') return null
      const isLocalSession = session.token.startsWith('local-')
      if (isLocalSession !== !API_URL) return null
      return session?.role === 'user' ? { ...session, permissions: sanitizePermissions(session.permissions) } : session
    } catch { return null }
  },
  setSession: (session: HubSession) => localStorage.setItem(SESSION_KEY, JSON.stringify(session)),
  clearSession: () => localStorage.removeItem(SESSION_KEY),

  setupAdmin: async (username: string, password: string) => {
    if (API_URL) throw new Error('Thiết lập tài khoản quản trị trên máy chủ Creator Hub.')
    username = username.trim()
    if (!username || password.length < 8) throw new Error('Nhập tài khoản và mật khẩu tối thiểu 8 ký tự.')
    const passwordHash = await hashText(password)
    const state = readLocalState()
    if (state.admin) throw new Error('Tài khoản admin local đã được thiết lập.')
    state.admin = { username, passwordHash }
    writeLocalState(state)
    return { session: { token: makeToken(), role: 'admin' as const, username, displayName: username, permissions: [] as HubPermission[] } }
  },

  loginAdmin: async (username: string, password: string) => {
    if (API_URL) return request<{ session: HubSession }>('/auth/admin/login', { method: 'POST', body: JSON.stringify({ username, password }) })
    const state = readLocalState()
    if (!state.admin) throw new Error('Chưa có admin local. Hãy chọn thiết lập admin lần đầu.')
    if (state.admin.username !== username.trim() || state.admin.passwordHash !== await hashText(password)) throw new Error('Sai tài khoản hoặc mật khẩu admin.')
    return { session: { token: makeToken(), role: 'admin' as const, username, displayName: username, permissions: [] as HubPermission[] } }
  },

  loginWithAccessCode: async (code: string) => {
    if (API_URL) {
      const response = await request<{ session: HubSession }>('/auth/access-code', { method: 'POST', body: JSON.stringify({ code }) })
      return { session: { ...response.session, permissions: sanitizePermissions(response.session.permissions) } }
    }
    const state = readLocalState()
    const normalized = code.trim().toUpperCase()
    const record = state.accessCodes.find(item => item.code === normalized && !item.revokedAt && (!item.expiresAt || new Date(item.expiresAt) > new Date()))
    if (!record) throw new Error('Mã truy cập không hợp lệ, đã hết hạn hoặc đã bị thu hồi.')
    record.useCount += 1
    record.lastUsedAt = new Date().toISOString()
    state.activity.unshift({ id: crypto.randomUUID(), createdAt: new Date().toISOString(), username: record.label || `user-${record.id.slice(0, 6)}`, accessCodeId: record.id, feature: 'auth', action: 'login_access_code', resource: 'Đăng nhập ứng dụng', metadata: {} })
    state.activity = state.activity.slice(0, 1000)
    writeLocalState(state)
    return { session: { token: makeToken(), role: 'user' as const, username: record.label || `user-${record.id.slice(0, 6)}`, displayName: record.label || 'Người dùng bên ngoài', permissions: sanitizePermissions(record.permissions), accessCodeId: record.id } }
  },

  listAccessCodes: async (session: HubSession) => {
    if (API_URL) {
      const { accessCodes } = await request<{ accessCodes: AccessCodeRecord[] }>('/admin/access-codes', {}, session.token)
      if (!Array.isArray(accessCodes)) throw new HubRequestError('Invalid access code list.')
      return accessCodes
    }
    return readLocalState().accessCodes
  },

  createAccessCode: async (session: HubSession, input: { code?: string; label: string; permissions: HubPermission[]; expiresAt?: string }) => {
    if (API_URL) return (await request<{ accessCode: AccessCodeRecord }>('/admin/access-codes', { method: 'POST', body: JSON.stringify(input) }, session.token)).accessCode
    const state = readLocalState()
    const code = input.code?.trim().toUpperCase() || `CH-${crypto.randomUUID().replace(/-/g, '').slice(0, 8).toUpperCase()}`
    if (state.accessCodes.some(item => item.code === code && !item.revokedAt)) throw new Error('Mã truy cập này đã tồn tại.')
    const record: AccessCodeRecord = { id: crypto.randomUUID(), code, label: input.label.trim() || 'Người dùng bên ngoài', permissions: sanitizePermissions(input.permissions), createdAt: new Date().toISOString(), expiresAt: input.expiresAt || undefined, useCount: 0 }
    state.accessCodes.unshift(record)
    writeLocalState(state)
    return record
  },

  updateAccessCode: async (session: HubSession, id: string, input: { code: string; label: string; permissions: HubPermission[]; expiresAt?: string }) => {
    if (API_URL) return (await request<{ accessCode: AccessCodeRecord }>(`/admin/access-codes/${encodeURIComponent(id)}`, { method: 'PATCH', body: JSON.stringify(input) }, session.token)).accessCode
    const state = readLocalState()
    const record = state.accessCodes.find(item => item.id === id)
    if (!record) throw new Error('Không tìm thấy mã truy cập.')
    const normalizedCode = input.code.trim().toUpperCase()
    if (!normalizedCode) throw new Error('Mã truy cập không được để trống.')
    if (state.accessCodes.some(item => item.id !== id && item.code === normalizedCode && !item.revokedAt)) throw new Error('Mã truy cập này đã tồn tại.')
    Object.assign(record, { code: normalizedCode, label: input.label.trim() || 'Người dùng bên ngoài', permissions: sanitizePermissions(input.permissions), expiresAt: input.expiresAt || undefined })
    writeLocalState(state)
    return record
  },

  revokeAccessCode: async (session: HubSession, id: string) => {
    if (API_URL) { await request(`/admin/access-codes/${encodeURIComponent(id)}`, { method: 'DELETE' }, session.token); return }
    const state = readLocalState()
    const record = state.accessCodes.find(item => item.id === id)
    if (record) record.revokedAt = new Date().toISOString()
    writeLocalState(state)
  },

  listActivity: async (session: HubSession) => {
    if (API_URL) {
      const { activity } = await request<{ activity: ActivityRecord[] }>('/admin/activity', {}, session.token)
      if (!Array.isArray(activity)) throw new HubRequestError('Invalid activity list.')
      return activity
    }
    return readLocalState().activity
  },

  track: async (session: HubSession | null, input: Omit<ActivityRecord, 'id' | 'createdAt' | 'username' | 'accessCodeId'>) => {
    if (!session) return
    if (API_URL) {
      await request('/activity', { method: 'POST', body: JSON.stringify(input) }, session.token).catch(() => {})
      return
    }
    const state = readLocalState()
    state.activity.unshift({ ...input, id: crypto.randomUUID(), createdAt: new Date().toISOString(), username: session.username, accessCodeId: session.accessCodeId })
    state.activity = state.activity.slice(0, 1000)
    writeLocalState(state)
  }
}

export const hasPermission = (session: HubSession | null, permission: HubPermission) =>
  Boolean(session && (session.role === 'admin' || (USER_PERMISSIONS.includes(permission) && session.permissions.includes(permission))))

export const hasFullFeatureAccess = (session: HubSession | null) =>
  Boolean(session && (session.role === 'admin' || USER_PERMISSIONS.every(permission => session.permissions.includes(permission))))
