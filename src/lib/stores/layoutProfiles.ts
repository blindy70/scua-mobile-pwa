import { writable, get } from 'svelte/store'

export interface WindowRect {
  label: string
  w: number
  h: number
  x: number
  y: number
}

export interface LayoutProfile {
  id: string
  name: string
  windows: WindowRect[]
  updatedAt: string
  zoom?: number
}

export const PROFILE_LABELS = ['visor', 'eventos', 'botonera', 'botonera-flotante', 'panel-control', 'exportar']

const LS_PROFILES = 'scua:layout-profiles'
const LS_LAST = 'scua:selected-layout'

export const layoutProfiles = writable<LayoutProfile[]>(loadProfiles())

function loadProfiles(): LayoutProfile[] {
  try {
    const raw = localStorage.getItem(LS_PROFILES)
    if (!raw) return []
    const v = JSON.parse(raw)
    return Array.isArray(v) ? v : []
  } catch {
    return []
  }
}

function persist(list: LayoutProfile[]) {
  layoutProfiles.set(list)
  try { localStorage.setItem(LS_PROFILES, JSON.stringify(list)) } catch {}
}

export function getProfiles(): LayoutProfile[] {
  return get(layoutProfiles)
}

export function saveProfile(name: string, rects: WindowRect[], zoom?: number): LayoutProfile {
  const profile: LayoutProfile = {
    id: crypto.randomUUID().slice(0, 8),
    name: (name || 'Disposición').trim(),
    windows: rects.filter(r => r.w > 0 && r.h > 0),
    updatedAt: new Date().toISOString(),
    zoom: zoom !== undefined && zoom >= 1 ? zoom : undefined,
  }
  const list = [...loadProfiles(), profile]
  persist(list)
  return profile
}

export function updateProfileName(id: string, name: string): void {
  const list = loadProfiles().map(p => p.id === id ? { ...p, name: (name || p.name).trim(), updatedAt: new Date().toISOString() } : p)
  persist(list)
}

export function updateProfileRects(id: string, rects: WindowRect[], zoom?: number): LayoutProfile | null {
  const list = loadProfiles()
  const idx = list.findIndex(p => p.id === id)
  if (idx === -1) return null
  const updated: LayoutProfile = {
    ...list[idx],
    windows: rects.filter(r => r.w > 0 && r.h > 0),
    updatedAt: new Date().toISOString(),
    zoom: zoom !== undefined && zoom >= 1 ? zoom : undefined,
  }
  list[idx] = updated
  persist(list)
  return updated
}

export function deleteProfile(id: string): void {
  persist(loadProfiles().filter(p => p.id !== id))
  if (getLastUsedId() === id) setLastUsedId('')
}

export function getProfile(id: string): LayoutProfile | null {
  return loadProfiles().find(p => p.id === id) ?? null
}

export function getLastUsedId(): string {
  try { return localStorage.getItem(LS_LAST) ?? '' } catch { return '' }
}

export function setLastUsedId(id: string): void {
  try { localStorage.setItem(LS_LAST, id) } catch {}
}
