import { invoke } from '@tauri-apps/api/core'
import { get } from 'svelte/store'
import { currentTime, videoDuration, isPlaying } from '../stores/videoStore'
import { liveSession, liveRecordingActive, type LiveSessionConfig } from '../stores/liveStore'
import { onEvent, publish, EVT_LIVE_ERROR, EVT_LIVE_NUDGE } from '../stores/syncBus'

const CHUNK_TIMESLICE_MS = 1500
const CLOCK_INTERVAL_MS = 250
const MAX_AUTO_RECOVERIES = 2

let localStream: MediaStream | null = null
let recorder: MediaRecorder | null = null
let clockTimer: ReturnType<typeof setInterval> | null = null
let segmentIndex = 0
let anchorPerf = 0
let anchorElapsed = 0
let appendQueue: Promise<void> = Promise.resolve()
let recoveriesUsed = 0
let stopping = false
let listenersRegistered = false

export function getLocalStream(): MediaStream | null {
  return localStream
}

export function pickMimeType(): { mimeType: string; ext: string } {
  const candidates: [string, string][] = [
    ['video/mp4;codecs="avc1.640028,mp4a.40.2"', 'mp4'],
    ['video/mp4', 'mp4'],
    ['video/webm;codecs=h264', 'webm'],
    ['video/webm;codecs=vp9', 'webm'],
    ['video/webm;codecs=vp8', 'webm'],
    ['video/webm', 'webm'],
  ]
  if (typeof MediaRecorder !== 'undefined') {
    for (const [mime, ext] of candidates) {
      try { if (MediaRecorder.isTypeSupported(mime)) return { mimeType: mime, ext } } catch {}
    }
  }
  return { mimeType: '', ext: 'webm' }
}

function segmentFileName(ext: string): string {
  return `seg${String(segmentIndex).padStart(4, '0')}.${ext}`
}

function elapsedSeconds(): number {
  return anchorElapsed + (performance.now() - anchorPerf) / 1000
}

function startClock() {
  stopClock()
  anchorPerf = performance.now()
  clockTimer = setInterval(() => {
    const t = elapsedSeconds()
    currentTime.set(t)
    videoDuration.set(t)
  }, CLOCK_INTERVAL_MS)
}

function stopClock() {
  if (clockTimer) {
    clearInterval(clockTimer)
    clockTimer = null
  }
}

function queueAppend(path: string, blob: Blob) {
  appendQueue = appendQueue.then(async () => {
    try {
      const buf = await blob.arrayBuffer()
      const dataB64 = arrayBufferToBase64(buf)
      await invoke('append_live_chunk', { projectId: currentCfg().projectId, fileName: path, dataB64 })
    } catch (e) {
      console.error('Error al escribir chunk de grabación:', e)
    }
  })
}

function arrayBufferToBase64(buf: ArrayBuffer): string {
  const bytes = new Uint8Array(buf)
  let binary = ''
  const slice = 0x8000
  for (let i = 0; i < bytes.length; i += slice) {
    binary += String.fromCharCode(...bytes.subarray(i, i + slice))
  }
  return btoa(binary)
}

let cfgCurrent: LiveSessionConfig | null = null

function currentCfg(): LiveSessionConfig {
  if (!cfgCurrent) throw new Error('Sesión en directo no inicializada')
  return cfgCurrent
}

async function acquireStream(cfg: LiveSessionConfig): Promise<MediaStream> {
  const audio: MediaTrackConstraints | boolean =
    cfg.audioDeviceId ? { deviceId: { exact: cfg.audioDeviceId } } : false
  return navigator.mediaDevices.getUserMedia({
    video: {
      deviceId: { exact: cfg.deviceId },
      width: { ideal: cfg.width },
      height: { ideal: cfg.height },
      frameRate: { ideal: cfg.frameRate },
    },
    audio,
  })
}

async function startRecorderSegment(cfg: LiveSessionConfig, stream: MediaStream) {
  const dir = await invoke<string>('get_live_dir', { projectId: cfg.projectId })
  const fileName = segmentFileName(cfg.ext || 'webm')
  const filePath = `${dir}\\${fileName}`

  recorder = new MediaRecorder(stream, {
    ...(cfg.mimeType ? { mimeType: cfg.mimeType } : {}),
    videoBitsPerSecond: cfg.videoBitsPerSecond,
    audioBitsPerSecond: 128_000,
  })
  recorder.ondataavailable = (e) => {
    if (e.data && e.data.size > 0) queueAppend(filePath, e.data)
  }
  recorder.start(CHUNK_TIMESLICE_MS)

  // Watch for device disconnection mid-match
  const track = stream.getVideoTracks()[0]
  if (track) {
    track.onended = () => { void handleStreamLost() }
  }

  liveRecordingActive.set(true)
  isPlaying.set(true)
  startClock()
}

async function handleStreamLost() {
  if (stopping) return
  await publish(EVT_LIVE_ERROR, { message: 'Se perdió la señal de la cámara.' })
  if (recoveriesUsed >= MAX_AUTO_RECOVERIES) return
  recoveriesUsed++
  prepareNewSegmentAfterInterruption()
  stopClock()
  teardownRecorderOnly()
  setTimeout(() => {
    void ensureLiveRunning().catch((e) => {
      console.error('Reintento de captura fallido:', e)
    })
  }, 2000)
}

function teardownRecorderOnly() {
  try { if (recorder && recorder.state !== 'inactive') recorder.stop() } catch {}
  recorder = null
}

/**
 * Ensures the camera stream + recorder are running in this window.
 * Called by VideoPlayer when it detects a live session without a local stream,
 * and automatically after device loss.
 */
export async function ensureLiveRunning(): Promise<MediaStream | null> {
  const cfg = get(liveSession)
  if (!cfg) return null
  if (!get(liveRecordingActive)) {
    // Brand new session (first segment)
    segmentIndex = 0
    anchorElapsed = 0
    recoveriesUsed = 0
  } else if (localStream && recorder && recorder.state === 'recording') {
    return localStream
  }
  cfgCurrent = cfg
  stopping = false
  if (!navigator.mediaDevices?.getUserMedia) {
    await publish(EVT_LIVE_ERROR, { message: 'Este entorno no permite el acceso a la cámara (getUserMedia no disponible).' })
    return null
  }

  let stream: MediaStream
  try {
    stream = await acquireStream(cfg)
  } catch (e: any) {
    const name = e?.name ?? ''
    let msg = `No se pudo acceder a la cámara: ${e?.message ?? e}`
    if (name === 'NotAllowedError') {
      msg = 'Permiso de cámara denegado. Revisa Privacidad de Windows (Cámara > aplicaciones de escritorio) y que ningún otro programa esté usando la capturadora.'
    } else if (name === 'NotFoundError') {
      msg = 'No se encontró el dispositivo de vídeo seleccionado.'
    } else if (name === 'NotReadableError') {
      msg = 'La cámara está siendo usada por otra aplicación o no responde.'
    }
    await publish(EVT_LIVE_ERROR, { message: msg })
    throw e
  }

  if (localStream && localStream !== stream) {
    for (const t of localStream.getTracks()) t.stop()
  }
  localStream = stream
  try {
    await startRecorderSegment(cfg, stream)
  } catch (e) {
    for (const t of stream.getTracks()) t.stop()
    localStream = null
    await publish(EVT_LIVE_ERROR, { message: `Error al iniciar la grabación: ${e}` })
    throw e
  }
  return stream
}

/** Stops recorder, flushes pending chunks to disk and releases the camera. */
export async function stopForFinalize(): Promise<void> {
  if (stopping) return
  stopping = true
  stopClock()
  if (recorder && recorder.state !== 'inactive') {
    await new Promise<void>((resolve) => {
      const r = recorder!
      r.onstop = () => resolve()
      try { r.requestData() } catch {}
      try { r.stop() } catch { resolve() }
    })
  }
  recorder = null
  await appendQueue
  for (const t of localStream?.getTracks() ?? []) t.stop()
  localStream = null
  liveRecordingActive.set(false)
}

/** Stops capture without flushing (discard flow). */
export function stopAndRelease() {
  stopping = true
  stopClock()
  teardownRecorderOnly()
  for (const t of localStream?.getTracks() ?? []) t.stop()
  localStream = null
  liveRecordingActive.set(false)
}

/** Prepares internal state so the next ensureLiveRunning starts a NEW segment continuing the clock. */
export function prepareNewSegmentAfterInterruption() {
  anchorElapsed = elapsedSeconds()
  segmentIndex++
}

export function setupLiveCaptureListeners(): () => void {
  if (listenersRegistered) return () => {}
  listenersRegistered = true
  const un1 = onEvent(EVT_LIVE_NUDGE, () => {
    void ensureLiveRunning().catch(() => {})
  })
  return () => {
    listenersRegistered = false
    un1()
  }
}
