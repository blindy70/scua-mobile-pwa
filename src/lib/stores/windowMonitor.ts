import { WebviewWindow, getCurrentWebviewWindow, type WebviewWindow as WebviewWindowType } from '@tauri-apps/api/webviewWindow'
import { LogicalSize, LogicalPosition } from '@tauri-apps/api/dpi'
import type { WindowRect, LayoutProfile } from './layoutProfiles'
import { confirm } from '@tauri-apps/plugin-dialog'
import { get } from 'svelte/store'
import { publish, onEvent, EVT_WINDOW_READY, EVT_SYNC_INIT, EVT_APP_QUIT, EVT_GROUP_RAISE, EVT_GROUP_MINIMIZE, EVT_GROUP_RESTORE } from './syncBus'
import { flushQueue, getPendingCount } from './persistence'
import { currentTime, isPlaying, videoDuration, videoPath } from './videoStore'
import { events, selectedEventIds, selectedFilters, detalleFilterVals, showFavoritesOnly } from './eventStore'
import { activeEventId, segmentEndTime, presentationQueue, presentationIndex } from './uiStore'
import { currentProject } from './projectStore'
import { selectedBotoneraId, currentBotoneraButtons } from './botoneraStore'
import { isLive, liveRecordingActive, liveSession } from './liveStore'

const POLL_INTERVAL = 1500

interface WindowConfig {
  label: string
  title: string
  w: number
  h: number
  x: number
  y: number
  decorations?: boolean
}

const ANALYSIS_WINDOWS: WindowConfig[] = [
  { label: 'visor', title: 'Visor', w: 960, h: 740, x: 320, y: 0, decorations: false },
  { label: 'eventos', title: 'Eventos', w: 320, h: 740, x: 0, y: 0 },
  { label: 'botonera', title: 'Botonera', w: 480, h: 400, x: 100, y: 100 },
  { label: 'panel-control', title: 'SCUA - Análisis', w: 1280, h: 280, x: 0, y: 740 },
]

export async function readWindowRect(w: WebviewWindowType): Promise<WindowRect | null> {
  try {
    const scale = await w.scaleFactor()
    const size = await w.innerSize()
    const pos = await w.outerPosition()
    const logicalPos = pos.toLogical(scale)
    return {
      label: w.label,
      w: Math.round(size.width / scale),
      h: Math.round(size.height / scale),
      x: Math.round(logicalPos.x),
      y: Math.round(logicalPos.y),
    }
  } catch {
    return null
  }
}

export async function captureWindowRects(labels: string[]): Promise<WindowRect[]> {
  const rects: WindowRect[] = []
  for (const label of labels) {
    try {
      const w = await WebviewWindow.getByLabel(label)
      if (!w) continue
      const r = await readWindowRect(w)
      if (r) rects.push(r)
    } catch {}
  }
  return rects
}

export async function applyWindowRect(label: string, rect: WindowRect) {
  try {
    const w = await WebviewWindow.getByLabel(label)
    if (!w) return false
    await w.setSize(new LogicalSize(rect.w, rect.h))
    await w.setPosition(new LogicalPosition(rect.x, rect.y))
    return true
  } catch { return false }
}

export function defaultWindowRect(label: string): WindowRect | null {
  const cfg = ANALYSIS_WINDOWS.find(c => c.label === label)
  if (!cfg) return null
  return { label: cfg.label, w: cfg.w, h: cfg.h, x: cfg.x, y: cfg.y }
}

export { ANALYSIS_WINDOWS }

function openWindow(cfg: WindowConfig) {
  try {
    const rect = getSelectedProfileRect(cfg.label) ?? { w: cfg.w, h: cfg.h, x: cfg.x, y: cfg.y }
    new WebviewWindow(cfg.label, {
      url: '/',
      title: cfg.title,
      width: rect.w,
      height: rect.h,
      x: rect.x,
      y: rect.y,
      decorations: cfg.decorations ?? true,
      resizable: true,
      visible: false,
    })
  } catch (e) {
    console.error(`Failed to reopen window ${cfg.label}:`, e)
  }
}

export function getSelectedProfileRect(label: string): WindowRect | null {
  try {
    const id = localStorage.getItem('scua:selected-layout')
    if (!id) return null
    const raw = localStorage.getItem('scua:layout-profiles')
    if (!raw) return null
    const profiles: LayoutProfile[] = JSON.parse(raw)
    const profile = profiles.find(p => p.id === id)
    return profile?.windows.find(r => r.label === label) ?? null
  } catch {
    return null
  }
}

const closingLabels = new Set<string>()

export function markClosing(label: string) {
  closingLabels.add(label)
}

export function unmarkClosing(label: string) {
  closingLabels.delete(label)
}

export function isClosing(label: string): boolean {
  return closingLabels.has(label)
}

export async function closeWindowMarked(label: string) {
  markClosing(label)
  try {
    const w = await WebviewWindow.getByLabel(label)
    if (w) await w.close()
  } catch {}
  unmarkClosing(label)
}

export async function closeWindowsMarked(labels: string[]) {
  for (const l of labels) markClosing(l)
  try {
    const wins = await Promise.all(labels.map(l => WebviewWindow.getByLabel(l)))
    await Promise.all(wins.filter(Boolean).map(w => w!.close()))
  } catch {}
  for (const l of labels) unmarkClosing(l)
}

export function markAllAnalysisClosing() {
  for (const cfg of ANALYSIS_WINDOWS) closingLabels.add(cfg.label)
  closingLabels.add('botonera-flotante')
  closingLabels.add('exportar')
}

export function startWindowMonitor(localLabel: string) {
  const siblings = ANALYSIS_WINDOWS.filter(w => w.label !== localLabel && w.label !== 'panel-control')

  const checkOnce = async () => {
    for (const sibling of siblings) {
      if (closingLabels.has(sibling.label)) continue
      try {
        const existing = await WebviewWindow.getByLabel(sibling.label)
        if (existing) continue
        // Double-check after a short delay to rule out transient false negatives
        await new Promise(r => setTimeout(r, 150))
        const recheck = await WebviewWindow.getByLabel(sibling.label)
        if (recheck || closingLabels.has(sibling.label)) continue
        openWindow(sibling)
      } catch {}
    }
  }

  let enabled = !document.hidden
  const onVis = () => {
    enabled = !document.hidden
    if (enabled) void checkOnce()
  }
  document.addEventListener('visibilitychange', onVis)

  const interval = setInterval(() => {
    if (!enabled) return
    void checkOnce()
  }, POLL_INTERVAL)

  return () => {
    clearInterval(interval)
    document.removeEventListener('visibilitychange', onVis)
  }
}

export function setupBackgroundFlush(): () => void {
  const onVis = () => {
    if (document.hidden) void flushQueue(4000)
  }
  const onPageHide = () => {
    void flushQueue(2000)
  }
  document.addEventListener('visibilitychange', onVis)
  window.addEventListener('pagehide', onPageHide)
  return () => {
    document.removeEventListener('visibilitychange', onVis)
    window.removeEventListener('pagehide', onPageHide)
  }
}

export function listenForAppQuit(): () => void {
  const win = getCurrentWebviewWindow()
  return onEvent(EVT_APP_QUIT, () => {
    win.close()
  })
}

export function setupQuitEmitter() {
  const win = getCurrentWebviewWindow()
  win.onCloseRequested(async () => {
    markAllAnalysisClosing()
    try { await flushQueue(4000) } catch {}
    try { await publish(EVT_APP_QUIT, {}) } catch {}
  })
}

const SIBLING_LABELS = ['visor', 'eventos', 'botonera', 'botonera-flotante', 'panel-control', 'exportar']

async function findOpenWindows(labels: string[]): Promise<string[]> {
  const open: string[] = []
  for (const label of labels) {
    try {
      const w = await WebviewWindow.getByLabel(label)
      if (w) open.push(label)
    } catch {}
  }
  return open
}

export function setupMainWindowQuitHandler(): () => void {
  const win = getCurrentWebviewWindow()
  if (win.label !== 'main') return () => {}
  let closing = false
  let prompting = false
  const unlistenPromise = win.onCloseRequested(async (e) => {
    if (closing) return
    e.preventDefault()
    if (prompting) return
    prompting = true
    const releaseGroup = suspendGroupManagement()
    try {
      const open = await findOpenWindows(SIBLING_LABELS)
      try { await flushQueue(4000) } catch {}
      if (open.length === 0) {
        markAllAnalysisClosing()
        closing = true
        await win.close()
        return
      }
      const ok = await confirm(
        'Tienes ventanas de an?lisis abiertas. ?Seguro que quieres cerrar la aplicaci?n? Se cerrar?n todas las ventanas.',
        { title: 'Cerrar SCUA' }
      ).catch(() => false)
      if (!ok) return
      markAllAnalysisClosing()
      closing = true
      for (const label of open) {
        try {
          const w = await WebviewWindow.getByLabel(label)
          if (w) await w.close()
        } catch {}
      }
      await win.close()
    } finally {
      prompting = false
      if (!closing) releaseGroup()
    }
  })
  return () => { unlistenPromise.then(un => un?.()).catch(() => {}) }
}

export function emitReady() {
  publish(EVT_WINDOW_READY, { label: getCurrentWebviewWindow().label })
}

interface FullState {
  currentProject: object | null
  videoPath: string
  currentTime: number
  isPlaying: boolean
  videoDuration: number
  events: object[]
  activeEventId: string | null
  segmentEndTime: number | null
  selectedBotoneraId: string
  currentBotoneraButtons: object[]
  selectedEventIds: string[]
  selectedFilters: string[]
  detalleFilterVals: string[]
  showFavoritesOnly: boolean
  isLive: boolean
  liveRecordingActive: boolean
  liveSession: object | null
  presentationQueue: string[] | null
  presentationIndex: number
}

export function getFullState(): FullState {
  return {
    currentProject: get(currentProject) as object | null,
    videoPath: get(videoPath),
    currentTime: get(currentTime),
    isPlaying: get(isPlaying),
    videoDuration: get(videoDuration),
    events: get(events) as object[],
    activeEventId: get(activeEventId),
    segmentEndTime: get(segmentEndTime),
    selectedBotoneraId: get(selectedBotoneraId),
    currentBotoneraButtons: get(currentBotoneraButtons) as object[],
    selectedEventIds: [...get(selectedEventIds)],
    selectedFilters: [...get(selectedFilters)],
    detalleFilterVals: [...get(detalleFilterVals)],
    showFavoritesOnly: get(showFavoritesOnly),
    isLive: get(isLive),
    liveRecordingActive: get(liveRecordingActive),
    liveSession: get(liveSession) as object | null,
    presentationQueue: get(presentationQueue),
    presentationIndex: get(presentationIndex),
  }
}

export function applyFullState(state: FullState) {
  selectedFilters.set(new Set(state.selectedFilters ?? []))
  detalleFilterVals.set(new Set(state.detalleFilterVals ?? []))
  showFavoritesOnly.set(!!state.showFavoritesOnly)
  const localProject = get(currentProject) as object | null
  const sameProject = !!(localProject && state.currentProject &&
    (localProject as any).id === (state.currentProject as any).id)
  if (sameProject && getPendingCount() > 0) {
    // Do not clobber unsaved local writes; still sync non-conflicting fields
    activeEventId.set(state.activeEventId)
    segmentEndTime.set(state.segmentEndTime)
    selectedEventIds.set(new Set(state.selectedEventIds ?? []))
    return
  }
  currentProject.set(state.currentProject as any)
  videoPath.set(state.videoPath)
  currentTime.set(state.currentTime)
  isPlaying.set(state.isPlaying)
  videoDuration.set(state.videoDuration)
  events.set(state.events as any)
  activeEventId.set(state.activeEventId)
  segmentEndTime.set(state.segmentEndTime)
  selectedBotoneraId.set(state.selectedBotoneraId)
  currentBotoneraButtons.set(state.currentBotoneraButtons as any)
  selectedEventIds.set(new Set(state.selectedEventIds ?? []))
  isLive.set(!!state.isLive)
  liveRecordingActive.set(!!state.liveRecordingActive)
  liveSession.set((state.liveSession as any) ?? null)
  presentationQueue.set(state.presentationQueue?.length ? state.presentationQueue : null)
  presentationIndex.set(state.presentationIndex ?? 0)
}

export function setupSyncInitResponder(): () => void {
  return onEvent<{ label: string }>(EVT_WINDOW_READY, () => {
    const currentProj = get(currentProject)
    if (!currentProj) return
    const state = getFullState()
    publish(EVT_SYNC_INIT, state)
  })
}

export function setupSyncInitListener(): () => void {
  return onEvent<FullState>(EVT_SYNC_INIT, (state) => {
    applyFullState(state)
    const win = getCurrentWebviewWindow()
    if (win.label !== 'panel-control') {
      void win.show()
    }
  })
}

const ANALYSIS_GROUP_LABELS = ['panel-control', 'visor', 'eventos', 'botonera']
const GROUP_SUPPRESS_MS = 1200
const GROUP_POLL_MS = 1000
const GROUP_FOCUS_DEFER_MS = 400
const GROUP_RAISE_PUBLISH_DELAY_MS = 80
const GROUP_MAX_RESCHEDULES = 3

let groupSuppressUntil = 0
let groupMinimized = false
let groupRaising = false
let groupIgnoreSelfFocusUntil = 0
let groupSuspendCount = 0

export function suspendGroupManagement(): () => void {
  groupSuspendCount++
  suppressGroupReactions()
  return () => {
    groupSuspendCount = Math.max(0, groupSuspendCount - 1)
    if (groupSuspendCount === 0) suppressGroupReactions()
  }
}

function isGroupSuspended() {
  return groupSuspendCount > 0
}

const sleep = (ms: number) => new Promise<void>(r => setTimeout(r, ms))

function suppressGroupReactions() {
  groupSuppressUntil = Math.max(groupSuppressUntil, Date.now() + GROUP_SUPPRESS_MS)
}

async function raiseAnalysisGroup(localLabel: string, force = false) {
  if (groupRaising || isGroupSuspended()) return
  if (!force && Date.now() < groupSuppressUntil) return
  groupRaising = true
  suppressGroupReactions()
  try {
    void publish(EVT_GROUP_RAISE, { origin: localLabel })
    await sleep(GROUP_RAISE_PUBLISH_DELAY_MS)
    if (isGroupSuspended()) return
    const self = await WebviewWindow.getByLabel(localLabel).catch(() => null)
    for (const label of ANALYSIS_GROUP_LABELS) {
      if (label === localLabel) continue
      if (isGroupSuspended()) return
      try {
        const w = await WebviewWindow.getByLabel(label)
        if (!w) continue
        await w.unminimize().catch(() => {})
        await w.show().catch(() => {})
        // Bring to front without stealing focus from the active window.
        await w.setAlwaysOnTop(true).catch(() => {})
        await w.setAlwaysOnTop(false).catch(() => {})
      } catch {}
    }
    if (self && !isGroupSuspended()) {
      // Reassert active window on top of siblings we just raised.
      await self.setAlwaysOnTop(true).catch(() => {})
      await self.setAlwaysOnTop(false).catch(() => {})
      try {
        if (!(await self.isFocused())) {
          groupIgnoreSelfFocusUntil = Date.now() + 500
          await self.setFocus().catch(() => {})
        }
      } catch {}
    }
  } catch {} finally {
    setTimeout(() => { groupRaising = false }, 350)
  }
}

function broadcastGroupMinimize(localLabel: string) {
  if (groupMinimized) return
  groupMinimized = true
  suppressGroupReactions()
  void publish(EVT_GROUP_MINIMIZE, { origin: localLabel })
}

export function minimizeAnalysisGroup(localLabel: string) {
  broadcastGroupMinimize(localLabel)
  void WebviewWindow.getByLabel(localLabel)
    .then(w => { if (w) void w.minimize().catch(() => {}) })
    .catch(() => {})
}

export function setupAnalysisWindowGroup(localLabel: string): () => void {
  const win = getCurrentWebviewWindow()
  let disposed = false
  let focusTimer: ReturnType<typeof setTimeout> | null = null
  let selfMinimized = false
  const cleanups: (() => void)[] = []

  const cancelPendingRaise = () => {
    if (focusTimer) {
      clearTimeout(focusTimer)
      focusTimer = null
    }
  }

  void win.isMinimized().then(v => { selfMinimized = !!v }).catch(() => {})

  const runRaise = (reschedules = 0) => {
    focusTimer = null
    if (disposed || isGroupSuspended()) return
    if (Date.now() < groupIgnoreSelfFocusUntil) return
    if (groupMinimized) return
    if (Date.now() < groupSuppressUntil) {
      if (reschedules >= GROUP_MAX_RESCHEDULES) return
      const wait = groupSuppressUntil - Date.now() + 150
      focusTimer = setTimeout(() => runRaise(reschedules + 1), wait)
      return
    }
    void (async () => {
      try {
        if (await win.isMinimized()) return
        if (!(await win.isFocused())) return
      } catch { return }
      if (disposed || isGroupSuspended()) return
      void raiseAnalysisGroup(localLabel)
    })()
  }

  const scheduleRaise = () => {
    if (isGroupSuspended()) return
    cancelPendingRaise()
    focusTimer = setTimeout(runRaise, GROUP_FOCUS_DEFER_MS)
  }

  const checkMinimizedSoon = () => {
    setTimeout(() => {
      if (disposed || isGroupSuspended()) return
      void win.isMinimized().then(m => {
        if (disposed || isGroupSuspended() || !m || selfMinimized) return
        selfMinimized = true
        broadcastGroupMinimize(localLabel)
      }).catch(() => {})
    }, 60)
  }

  void win.onFocusChanged(({ payload: focused }) => {
    if (disposed) return
    if (focused) {
      if (isGroupSuspended() || Date.now() < groupIgnoreSelfFocusUntil) return
      scheduleRaise()
    } else {
      checkMinimizedSoon()
    }
  }).then(fn => { if (fn) cleanups.push(fn) }).catch(() => {})

  cleanups.push(onEvent<{ origin: string }>(EVT_GROUP_RAISE, () => {
    suppressGroupReactions()
    cancelPendingRaise()
  }))

  cleanups.push(onEvent<{ origin: string }>(EVT_GROUP_MINIMIZE, () => {
    groupMinimized = true
    suppressGroupReactions()
    cancelPendingRaise()
    if (disposed) return
    void win.minimize().catch(() => {})
  }))

  cleanups.push(onEvent<{ origin: string }>(EVT_GROUP_RESTORE, () => {
    groupMinimized = false
    suppressGroupReactions()
    cancelPendingRaise()
    if (disposed) return
    void win.unminimize().catch(() => {})
    void win.show().catch(() => {})
  }))

  const poll = setInterval(() => {
    if (disposed || isGroupSuspended()) return
    void win.isMinimized().then(m => {
      if (disposed || isGroupSuspended() || m === selfMinimized) return
      selfMinimized = m
      if (m) {
        broadcastGroupMinimize(localLabel)
      } else if (groupMinimized) {
        groupMinimized = false
        suppressGroupReactions()
        void publish(EVT_GROUP_RESTORE, { origin: localLabel })
        void raiseAnalysisGroup(localLabel, true)
      }
    }).catch(() => {})
  }, GROUP_POLL_MS)

  return () => {
    disposed = true
    cancelPendingRaise()
    clearInterval(poll)
    for (const fn of cleanups) fn()
  }
}
