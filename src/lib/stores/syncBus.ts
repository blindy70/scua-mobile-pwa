import { writable, type Writable } from 'svelte/store'
import { emit, listen } from '@tauri-apps/api/event'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'

const windowLabel = getCurrentWebviewWindow().label

type SyncPayload<T> = T & { _sender: string }

export function publish<T>(event: string, payload: T) {
  return emit(event, { ...payload, _sender: windowLabel })
}

export function onEvent<T>(event: string, callback: (payload: T) => void): () => void {
  let cleanup: (() => void) | null = null
  listen<SyncPayload<T>>(event, (ev) => {
    if (ev.payload._sender === windowLabel) return
    const { _sender, ...rest } = ev.payload
    callback(rest as T)
  }).then(fn => { cleanup = fn })
  return () => { cleanup?.() }
}

export function createSyncedStore<T>(initial: T, event: string): Writable<T> {
  const store = writable<T>(initial)
  onEvent<{ value: T }>(event, (data) => {
    store.set(data.value)
  })
  return {
    subscribe: store.subscribe,
    set(value: T) {
      store.set(value)
      publish(event, { value })
    },
    update(fn: (v: T) => T) {
      store.update((val) => {
        const next = fn(val)
        publish(event, { value: next })
        return next
      })
    },
  }
}

export const SYNC_TIMEUPDATE = 'sync:timeupdate'
export const SYNC_DURATION = 'sync:duration'
export const SYNC_PLAYING = 'sync:playing'
export const SYNC_VIDEO_PATH = 'sync:video-path'
export const SYNC_PROJECT = 'sync:project'
export const SYNC_ACTIVE_EVENT = 'sync:active-event'
export const SYNC_SEGMENT_END = 'sync:segment-end'
export const SYNC_DRAWING_OPEN = 'sync:drawing-open'
export const SYNC_FREEZE_ACTIVE = 'sync:freeze-active'
export const SYNC_PROJECT_STROKES = 'sync:project-strokes'
export const SYNC_EVENTS = 'sync:events'
export const SYNC_SELECTED_EVENTS = 'sync:selected-events'
export const SYNC_SELECTED_FILTERS = 'sync:selected-filters'
export const SYNC_DETAIL_FILTERS = 'sync:detail-filters'
export const SYNC_FAVORITES_ONLY = 'sync:favorites-only'
export const SYNC_BOTONERA_ID = 'sync:botonera-id'
export const SYNC_BOTONERA_BUTTONS = 'sync:botonera-buttons'
export const SYNC_LIVE_ACTIVE = 'sync:live-active'
export const SYNC_LIVE_RECORDING = 'sync:live-recording'
export const SYNC_LIVE_SESSION = 'sync:live-session'
export const SYNC_PRESENTATION_QUEUE = 'sync:presentation-queue'
export const SYNC_PRESENTATION_INDEX = 'sync:presentation-index'
export const EVT_WINDOW_READY = 'window:ready'
export const EVT_SYNC_INIT = 'sync:init'
export const EVT_APP_QUIT = 'app:quit'
export const EVT_LIVE_FINALIZE = 'live:finalize'
export const EVT_LIVE_DISCARD = 'live:discard'
export const EVT_LIVE_NUDGE = 'live:nudge'
export const EVT_LIVE_ERROR = 'live:error'
export const EVT_LIVE_FINALIZED = 'live:finalized'
export const EVT_PROJECTS_OPEN = 'projects:open'
export const EVT_GROUP_RAISE = 'group:raise'
export const EVT_GROUP_MINIMIZE = 'group:minimize'
export const EVT_GROUP_RESTORE = 'group:restore'
