import { WebviewWindow, getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { confirm } from '@tauri-apps/plugin-dialog'
import { get } from 'svelte/store'
import { publish, onEvent, EVT_WINDOW_READY, EVT_SYNC_INIT, EVT_APP_QUIT } from './syncBus'
import { flushQueue, getPendingCount } from './persistence'
import { currentTime, isPlaying, videoDuration, videoPath } from './videoStore'
import { events, selectedEventIds } from './eventStore'
import { activeEventId, segmentEndTime } from './uiStore'
import { currentProject } from './projectStore'
import { selectedBotoneraId, currentBotoneraButtons } from './botoneraStore'

const POLL_INTERVAL = 3000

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

function openWindow(cfg: WindowConfig) {
  try {
    new WebviewWindow(cfg.label, {
      url: '/',
      title: cfg.title,
      width: cfg.w,
      height: cfg.h,
      x: cfg.x,
      y: cfg.y,
      decorations: cfg.decorations ?? true,
      resizable: true,
    })
  } catch (e) {
    console.error(`Failed to reopen window ${cfg.label}:`, e)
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
        await new Promise(r => setTimeout(r, 400))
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
  const unlistenPromise = win.onCloseRequested(async (e) => {
    if (closing) return
    e.preventDefault()
    const open = await findOpenWindows(SIBLING_LABELS)
    try { await flushQueue(4000) } catch {}
    if (open.length === 0) {
      markAllAnalysisClosing()
      closing = true
      await win.close()
      return
    }
    const ok = await confirm(
      'Tienes ventanas de análisis abiertas. ¿Seguro que quieres cerrar la aplicación? Se cerrarán todas las ventanas.',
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
  }
}

export function applyFullState(state: FullState) {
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
  })
}
