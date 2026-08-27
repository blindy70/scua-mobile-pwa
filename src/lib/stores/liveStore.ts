import { createSyncedStore, SYNC_LIVE_ACTIVE, SYNC_LIVE_RECORDING, SYNC_LIVE_SESSION } from './syncBus'

export interface LiveSessionConfig {
  projectId: string
  projectName: string
  deviceId: string
  deviceLabel: string
  audioDeviceId: string | null
  width: number
  height: number
  frameRate: number
  videoBitsPerSecond: number
  mimeType: string
  ext: string
}

export const isLive = createSyncedStore<boolean>(false, SYNC_LIVE_ACTIVE)
export const liveRecordingActive = createSyncedStore<boolean>(false, SYNC_LIVE_RECORDING)
export const liveSession = createSyncedStore<LiveSessionConfig | null>(null, SYNC_LIVE_SESSION)

const LS_PREFIX = 'scua:live-session:'

export function persistLiveSession(cfg: LiveSessionConfig) {
  try { localStorage.setItem(LS_PREFIX + cfg.projectId, JSON.stringify(cfg)) } catch {}
}

export function loadPersistedLiveSession(projectId: string): LiveSessionConfig | null {
  try {
    const raw = localStorage.getItem(LS_PREFIX + projectId)
    return raw ? JSON.parse(raw) as LiveSessionConfig : null
  } catch {
    return null
  }
}

export function clearPersistedLiveSession(projectId: string) {
  try { localStorage.removeItem(LS_PREFIX + projectId) } catch {}
}
