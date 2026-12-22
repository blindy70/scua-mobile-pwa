<script lang="ts">
  import { onMount, onDestroy } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { videoPath, videoDuration, currentTime, isPlaying, volume } from '../stores/videoStore'
  import { videoElement } from '../stores/videoRefStore'
import { segmentEndTime, activeEventId, presentationQueue, presentationIndex, stopPresentation, freezeActive, projectStrokes, drawingOpen } from '../stores/uiStore'
import { filteredEvents, events } from '../stores/eventStore'
import { get } from 'svelte/store'
  import { isLive, liveRecordingActive, liveSession } from '../stores/liveStore'
  import {
    getLocalStream,
    ensureLiveRunning,
    setupLiveCaptureListeners,
    stopForFinalize,
    stopAndRelease,
  } from '../services/liveCapture'
  import { onEvent, EVT_LIVE_ERROR, EVT_LIVE_FINALIZE, EVT_LIVE_DISCARD } from '../stores/syncBus'

  let videoEl = $state<HTMLVideoElement | null>(null)
  let containerEl: HTMLDivElement

  let showControls = $state(true)
  let controlsTimer: ReturnType<typeof setTimeout>
  let videoUrl = $state('')
  let loadError = $state('')

  let liveEl = $state<HTMLVideoElement | null>(null)
  let liveMuted = $state(false)
  let liveErrorMsg = $state('')

  // --- Salto configurable y velocidad de reproducción ---
  function loadStoredNumber(key: string, fallback: number, valid: number[]): number {
    try {
      const v = parseFloat(localStorage.getItem(key) ?? '')
      return valid.includes(v) ? v : fallback
    } catch { return fallback }
  }

  const SEEK_STEPS = [1, 2, 3, 4, 5, 10, 20, 30]
  const PLAYBACK_RATES = [0.5, 0.75, 1, 1.25, 1.5, 1.75, 2]

  let seekStep = $state(loadStoredNumber('scua:seek-step', 5, SEEK_STEPS))
  let playbackRate = $state(loadStoredNumber('scua:playback-rate', 1, PLAYBACK_RATES))

  function rateLabel(v: number): string {
    return 'x' + String(v).replace('.', ',')
  }

  $effect(() => {
    try { localStorage.setItem('scua:seek-step', String(seekStep)) } catch {}
  })
  $effect(() => {
    try { localStorage.setItem('scua:playback-rate', String(playbackRate)) } catch {}
  })
  $effect(() => {
    if (videoEl && !$isLive) videoEl.playbackRate = playbackRate
  })

  function seekBy(delta: number) {
    if (!videoEl) return
    const max = isNaN(videoEl.duration) ? Infinity : videoEl.duration
    videoEl.currentTime = Math.min(max, Math.max(0, videoEl.currentTime + delta))
  }

  function handleLoadedMetadata() {
    handleTimeUpdate()
    if (videoEl) videoEl.playbackRate = playbackRate
  }

  $effect(() => {
    if (videoEl) videoElement.set(videoEl)
  })

  // Live capture lifecycle: start/restart capture when a live session exists without a local stream.
  $effect(() => {
    if (!$isLive || !$liveSession) return
    const el = liveEl
    if (!el) return
    let cancelled = false
    ;(async () => {
      try {
        const s = getLocalStream() ?? await ensureLiveRunning()
        if (!cancelled && s) el.srcObject = s
      } catch {}
    })()
    return () => { cancelled = true }
  })

  // Attach stream as soon as it becomes available after a recovery.
  $effect(() => {
    if (!$isLive) return
    const el = liveEl
    const s = getLocalStream()
    if (el && s && el.srcObject !== s) el.srcObject = s
  })

  $effect(() => {
    if (!videoEl) return
    const unsubTime = currentTime.subscribe(t => {
      if ($isLive) return
      if (videoEl && Math.abs(videoEl.currentTime - t) > 0.25) {
        videoEl.currentTime = t
      }
    })
    const unsubPlay = isPlaying.subscribe(p => {
      if (!videoEl || $isLive) return
      if (p) videoEl.play()
      else videoEl.pause()
    })
    const unsubVol = volume.subscribe(v => {
      if (liveEl) liveEl.volume = v
      if (videoEl) videoEl.volume = v
    })
    return () => { unsubTime(); unsubPlay(); unsubVol() }
  })

  function maybeHandleSegmentEnd() {
    if (!videoEl) return false
    const segEnd = get(segmentEndTime)
    if (segEnd === null || get(isLive)) return false
    // Skip auto-stop when near the actual end of the video (last event in a batch / end of file)
    const atVideoEnd = videoEl.duration > 0 && segEnd >= videoEl.duration - 0.5
    if (videoEl.currentTime < segEnd || atVideoEnd) return false
    videoEl.pause()
    isPlaying.set(false)
    // Stay at event end (do not jump back to start). advancePresentation() will
    // move to next event when in presentation mode.
    videoEl.currentTime = segEnd
    currentTime.set(segEnd)
    lastPublishedTime = segEnd
    segmentEndTime.set(null)
    advancePresentation()
    return true
  }

  $effect(() => {
    const end = $segmentEndTime
    const activeId = $activeEventId
    const playing = $isPlaying
    if (!end || !activeId || !playing || $isLive) return
    const timer = setInterval(() => { maybeHandleSegmentEnd() }, 100)
    return () => clearInterval(timer)
  })

  // --- Congelación (freeze-frame) por frame con dibujos ---
  let freezeCountdown = $state(0)
  let freezeTimer: ReturnType<typeof setInterval> | null = null
  let triggeredFreezeTimes = new Set<number>()
  let freezeEventId: string | null = null

  function freezePointsFor(aEventId: string): { time: number; dur: number }[] {
    const map = new Map<number, number>()
    for (const s of $projectStrokes) {
      if (s.eventId !== aEventId || s.frameTime === undefined) continue
      map.set(s.frameTime, Math.max(map.get(s.frameTime) ?? 0, s.freezeDuration ?? 4))
    }
    return [...map.entries()]
      .map(([time, dur]) => ({ time, dur }))
      .sort((a, b) => a.time - b.time)
  }

  function resumeFromFreeze() {
    if (freezeTimer) { clearInterval(freezeTimer); freezeTimer = null }
    freezeCountdown = 0
    freezeActive.set(false)
    if (videoEl) videoEl.play().catch(() => {})
  }

  function triggerFreeze(startTime: number, duration: number) {
    if (!videoEl) return
    videoEl.currentTime = startTime
    currentTime.set(startTime)
    videoEl.pause()
    isPlaying.set(false)
    freezeActive.set(true)
    freezeCountdown = duration
    if (freezeTimer) clearInterval(freezeTimer)
    freezeTimer = setInterval(() => {
      freezeCountdown -= 0.1
      if (freezeCountdown <= 0) {
        resumeFromFreeze()
      }
    }, 100)
  }

  // Auto-congelado durante la reproducción: congela en cada frame con dibujos
  // del evento activo (tanto en modo visionado como mientras se dibuja), con su
  // propia duración, y reanuda desde ese mismo frame.
  let prevDrawingOpen = false
  $effect(() => {
    if (!videoEl || $isLive) return
    if ($drawingOpen && !prevDrawingOpen) {
      // Al ABRIR el modo dibujo, permite volver a congelar los frames dibujados
      // aunque ya se hubieran visto antes (sesión nueva de dibujo).
      freezeEventId = null
      triggeredFreezeTimes = new Set()
    }
    prevDrawingOpen = $drawingOpen
    if ($freezeActive || !$isPlaying) return
    const aeId = $activeEventId
    if (!aeId) return
    if (freezeEventId !== aeId) {
      freezeEventId = aeId
      triggeredFreezeTimes = new Set()
    }
    const ev = $filteredEvents.find(e => e.id === aeId)
    if (!ev) return
    const points = freezePointsFor(aeId)
    if (points.length === 0) return
    const el = videoEl
    const check = () => {
      if (el.paused) return
      const ct = el.currentTime
      for (const p of points) {
        if (ct >= p.time && ct < ev.end_time && !triggeredFreezeTimes.has(p.time)) {
          triggeredFreezeTimes.add(p.time)
          triggerFreeze(p.time, p.dur)
          return
        }
      }
    }
    const timer = setInterval(check, 100)
    return () => clearInterval(timer)
  })

  $effect(() => {
    if (!$activeEventId) {
      if (freezeTimer) { clearInterval(freezeTimer); freezeTimer = null }
      freezeCountdown = 0
      freezeActive.set(false)
      freezeEventId = null
      triggeredFreezeTimes = new Set()
    }
  })

  $effect(() => {
    const path = $videoPath
    videoUrl = ''
    loadError = ''
    if (!path || $isLive) return
    let cancelled = false
    ;(async () => {
      try {
        const url = await invoke<string>('get_video_url', { path })
        if (cancelled) return
        videoUrl = url
      } catch (e: any) {
        if (!cancelled) loadError = `Error: ${e}`
      }
    })()
    return () => { cancelled = true }
  })

  let cleanups: (() => void)[] = []
  onMount(() => {
    cleanups.push(setupLiveCaptureListeners())
    cleanups.push(onEvent(EVT_LIVE_FINALIZE, () => { void stopForFinalize() }))
    cleanups.push(onEvent(EVT_LIVE_DISCARD, () => { stopAndRelease() }))
    cleanups.push(onEvent<{ message?: string }>(EVT_LIVE_ERROR, (p) => {
      liveErrorMsg = p?.message ?? 'Error de captura en directo'
    }))
  })
  onDestroy(() => {
    for (const fn of cleanups) fn()
  })

  let lastPublishedTime = -1
  let lastPublishedDuration = -1

  function handleTimeUpdate() {
    if (!videoEl || $isLive) return
    const t = videoEl.currentTime
    // Throttle cross-window sync: publish on >=150ms change or while paused.
    if (!get(isPlaying) || Math.abs(t - lastPublishedTime) >= 0.15) {
      currentTime.set(t)
      lastPublishedTime = t
    }
    const dur = videoEl.duration
    if (dur && !isNaN(dur) && Math.abs(dur - lastPublishedDuration) > 0.05) {
      videoDuration.set(dur)
      lastPublishedDuration = dur
    }
    maybeHandleSegmentEnd()
  }

  function handlePlay() { isPlaying.set(true) }
  function handlePause() { isPlaying.set(false) }

  // --- Modo Presentación (favoritos encadenados) ---
  function playQueueEvent(id: string) {
    const ev = get(events).find(e => e.id === id)
    if (!ev || !videoEl) return
    activeEventId.set(ev.id)
    currentTime.set(ev.start_time)
    segmentEndTime.set(ev.end_time)
    videoEl.currentTime = ev.start_time
    void videoEl.play().catch(() => {})
  }

  function jumpPresentation(delta: number) {
    const queue = get(presentationQueue)
    if (!queue) return
    let idx = get(presentationIndex) + delta
    while (idx >= 0 && idx < queue.length && !get(events).some(e => e.id === queue[idx])) {
      idx += delta > 0 ? 1 : -1
    }
    if (idx < 0 || idx >= queue.length) return
    presentationIndex.set(idx)
    playQueueEvent(queue[idx])
  }

  function advancePresentation() {
    const queue = get(presentationQueue)
    if (!queue) return
    let idx = get(presentationIndex) + 1
    while (idx < queue.length && !get(events).some(e => e.id === queue[idx])) {
      idx++
    }
    if (idx >= queue.length) {
      stopPresentation()
      segmentEndTime.set(null)
      return
    }
    presentationIndex.set(idx)
    playQueueEvent(queue[idx])
  }

  function togglePlay() {
    if (!videoEl) return
    if (videoEl.paused) videoEl.play(); else videoEl.pause()
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return
    if ($isLive) {
      switch (e.code) {
        case 'Space': e.preventDefault(); liveMuted = !liveMuted; break
        case 'KeyF': e.preventDefault(); document.fullscreenElement ? document.exitFullscreen() : containerEl?.requestFullscreen(); break
      }
      return
    }
    if ($presentationQueue) {
      switch (e.code) {
        case 'ArrowRight': e.preventDefault(); jumpPresentation(1); return
        case 'ArrowLeft': e.preventDefault(); jumpPresentation(-1); return
        case 'Escape': e.preventDefault(); stopPresentation(); return
        case 'Space': e.preventDefault(); togglePlay(); return
      }
    }
    if (!videoEl) return
    switch (e.code) {
      case 'Space': e.preventDefault(); togglePlay(); break
      case 'ArrowLeft': e.preventDefault(); seekBy(-seekStep); break
      case 'ArrowRight': e.preventDefault(); seekBy(seekStep); break
      case 'ArrowUp': e.preventDefault(); videoEl.volume = Math.min(1, videoEl.volume + 0.1); volume.set(videoEl.volume); break
      case 'ArrowDown': e.preventDefault(); videoEl.volume = Math.max(0, videoEl.volume - 0.1); volume.set(videoEl.volume); break
      case 'KeyF': e.preventDefault(); document.fullscreenElement ? document.exitFullscreen() : containerEl.requestFullscreen(); break
    }
  }

  function handleMouseMove() {
    showControls = true; clearTimeout(controlsTimer); controlsTimer = setTimeout(() => showControls = false, 2000)
  }

  function formatTime(s: number): string {
    if (isNaN(s)) return '00:00'
    const m = Math.floor(s / 60); const sec = Math.floor(s % 60)
    return `${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
  }

  let currentTimeDisplay = $derived(formatTime($currentTime))
  let durationDisplay = $derived(formatTime($videoDuration))
</script>

<svelte:window onkeydown={handleKeydown} />

<div
  bind:this={containerEl}
  class="relative bg-surface-video rounded-lg overflow-hidden group h-full"
  role="application"
  onmousemove={handleMouseMove}
  onmouseleave={() => showControls = false}
>
  {#if $presentationQueue && !$isLive}
    <div class="absolute top-2 left-3 z-20 flex items-center gap-1 px-2 py-1 rounded-lg bg-yellow-500 text-black text-xs font-semibold shadow-lg select-none">
      <span class="mr-1 whitespace-nowrap">▶ {$presentationIndex + 1}/{$presentationQueue.length}</span>
      <button onclick={() => jumpPresentation(-1)} title="Anterior (←)" class="px-1 rounded hover:bg-black/15 transition-colors">⏮</button>
      <button onclick={() => togglePlay()} title="Pausa / Reanudar (Espacio)" class="px-1 rounded hover:bg-black/15 transition-colors">⏯</button>
      <button onclick={() => jumpPresentation(1)} title="Siguiente (→)" class="px-1 rounded hover:bg-black/15 transition-colors">⏭</button>
      <button onclick={() => stopPresentation()} title="Salir (Esc)" class="px-1 rounded hover:bg-black/15 transition-colors">✕</button>
    </div>
  {/if}
  {#if $isLive}
    <video
      bind:this={liveEl}
      autoplay
      playsinline
      muted={liveMuted}
      class="w-full h-full object-contain"
    ></video>

    <div class="absolute top-2 right-3 flex items-center gap-2 z-10">
      {#if $liveRecordingActive}
        <span class="flex items-center gap-1.5 px-2 py-0.5 rounded-full bg-black/60 text-content-inverse text-[11px] font-semibold tracking-wide">
          <span class="w-2 h-2 rounded-full bg-red-500 animate-pulse"></span>REC
        </span>
      {/if}
      <span class="px-2 py-0.5 rounded-full bg-red-600 text-white text-[11px] font-bold tracking-widest">EN DIRECTO</span>
    </div>

    {#if liveErrorMsg}
      <div class="absolute inset-x-4 top-12 z-20 px-3 py-2 rounded-lg bg-red-900/90 text-content-inverse text-xs flex items-center gap-2">
        <svg class="w-4 h-4 flex-shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M12 9v4m0 4h.01M10.29 3.86L1.82 18a2 2 0 001.71 3h16.94a2 2 0 001.71-3L13.71 3.86a2 2 0 00-3.42 0z"/></svg>
        <span class="flex-1">{liveErrorMsg}</span>
        <button
          type="button"
          onclick={() => { liveErrorMsg = '' }}
          class="flex-shrink-0 w-5 h-5 flex items-center justify-center rounded hover:bg-white/20 transition-colors"
          title="Descartar aviso"
        >✕</button>
      </div>
    {:else if !$liveRecordingActive}
      <div class="absolute inset-0 flex items-center justify-center pointer-events-none">
        <p class="text-content-dim text-sm bg-black/50 px-4 py-2 rounded-lg">Iniciando captura en directo…</p>
      </div>
    {/if}

    <div class="absolute bottom-0 left-0 right-0 bg-gradient-to-t from-surface-video/80 to-transparent p-3 transition-opacity duration-300"
      class:opacity-0={!showControls}
      class:opacity-100={showControls}
    >
      <div class="h-1 rounded-full bg-white/30 mb-2 overflow-hidden">
        <div class="h-full bg-red-500 transition-all duration-300" style="width: {$videoDuration > 0 ? Math.min(100, ($currentTime / $videoDuration) * 100) : 0}%"></div>
      </div>
      <div class="flex items-center justify-between text-content-inverse text-xs">
        <div class="flex items-center gap-2">
          <button
            onclick={() => { liveMuted = !liveMuted }}
            title={liveMuted ? 'Activar sonido (Espacio)' : 'Silenciar (Espacio)'}
            class="hover:text-accent transition-colors p-1"
          >
            {#if liveMuted}
              <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M5.586 15H4a1 1 0 01-1-1v-4a1 1 0 011-1h1.586l4.707-4.707C10.923 3.663 12 4.109 12 5v14c0 .891-1.077 1.337-1.707.707L5.586 15zM17 14l4-4m0 4l-4-4"/></svg>
            {:else}
              <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M15.536 8.464a5 5 0 010 7.072m2.828-9.9a9 9 0 010 12.728M5.586 15H4a1 1 0 01-1-1v-4a1 1 0 011-1h1.586l4.707-4.707C10.923 3.663 12 4.109 12 5v14c0 .891-1.077 1.337-1.707.707L5.586 15z"/></svg>
            {/if}
          </button>
          <button
            onclick={() => document.fullscreenElement ? document.exitFullscreen() : containerEl?.requestFullscreen()}
            title="Pantalla completa (F)"
            class="hover:text-accent transition-colors p-1"
          >
            <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M4 8V4m0 0h4M4 4l5 5m11-1V4m0 0h-4m4 0l-5 5M4 16v4m0 0h4m-4 0l5-5m11 5l-5-5m5 5v-4m0 4h-4"/></svg>
          </button>
        </div>
        <div class="flex items-center gap-2 tabular-nums">
          <span>{currentTimeDisplay}</span>
          <span class="text-red-400 font-semibold">● EN DIRECTO</span>
        </div>
      </div>
    </div>
  {:else if loadError}
    <div class="flex items-center justify-center h-full text-red-400 p-8 text-center text-sm">
      <p>{loadError}</p>
    </div>
  {:else if videoUrl}
    <video
      bind:this={videoEl}
      src={videoUrl}
      crossorigin="anonymous"
      class="w-full h-full object-contain cursor-pointer"
      ontimeupdate={handleTimeUpdate}
      onplay={handlePlay}
      onpause={handlePause}
      onloadedmetadata={handleLoadedMetadata}
      onclick={togglePlay}
    >
      <track kind="captions" />
    </video>
    {#if $activeEventId}
      {@const ev = $filteredEvents.find(e => e.id === $activeEventId)}
      <div class="absolute top-0 left-0 right-0 flex items-center gap-2 px-3 py-1.5 bg-primary-dark/70 text-content-inverse text-xs z-10">
        <span class="font-semibold uppercase tracking-wide text-[10px]">📌 Evento:</span>
        {#if ev}
          <span class="w-2 h-2 rounded-full inline-block flex-shrink-0" style="background:{ev.color}"></span>
          <span class="truncate">{ev.label}</span>
          <span class="text-content-inverse/60">{formatTime(ev.start_time)}–{formatTime(ev.end_time)}</span>
        {/if}
        <button
          onclick={() => { activeEventId.set(null); segmentEndTime.set(null) }}
          class="ml-auto flex-shrink-0 w-5 h-5 flex items-center justify-center rounded text-[10px] hover:bg-white/20 transition-colors"
          title="Salir del modo evento"
        >✕</button>
      </div>
      {#if ev}
        <div class="absolute bottom-16 left-0 right-0 z-20 px-3 transition-opacity duration-300"
          class:opacity-0={!showControls}
          class:opacity-100={showControls}
        >
          <div class="flex items-center gap-2 px-3 py-1.5 bg-surface-alt/90 rounded-lg text-xs">
            <span class="font-semibold text-content-secondary truncate max-w-[80px]">{ev.label}</span>
            <input type="range"
              min={ev.start_time} max={ev.end_time}
              value={$currentTime}
              step="0.1"
              class="flex-1 h-1 accent-primary cursor-pointer"
              oninput={(e) => { const val = parseFloat((e.target as HTMLInputElement).value); if (videoEl) { videoEl.currentTime = val; currentTime.set(val) } }}
            />
            <span class="text-content-muted whitespace-nowrap tabular-nums">{formatTime(Math.max(0, $currentTime - ev.start_time))} / {formatTime(ev.end_time - ev.start_time)}</span>
          </div>
        </div>
      {/if}
    {/if}
    {#if $freezeActive}
      <div class="absolute top-14 left-1/2 -translate-x-1/2 z-20 flex items-center gap-3 px-4 py-2 bg-primary-dark/90 text-content-inverse rounded-lg shadow-lg">
        <span class="flex items-center gap-1.5 text-xs font-semibold">
          <span class="w-2 h-2 rounded-full bg-yellow-400 animate-pulse"></span>
          ⏸ ANÁLISIS
        </span>
        <span class="text-[11px] tabular-nums text-content-inverse/80">{freezeCountdown.toFixed(1)}s</span>
        <button
          onclick={resumeFromFreeze}
          class="px-3 py-1 bg-yellow-500 hover:bg-yellow-400 text-black text-[11px] font-semibold rounded transition-colors"
        >Continuar</button>
      </div>
    {/if}
    <div class="absolute bottom-0 left-0 right-0 bg-gradient-to-t from-surface-video/80 to-transparent p-3 transition-opacity duration-300"
      class:opacity-0={!showControls}
      class:opacity-100={showControls}
    >
      <input type="range" min="0" max={$videoDuration || 0} value={$currentTime}
        class="w-full h-1 appearance-none bg-white/30 rounded-full cursor-pointer accent-primary"
        oninput={(e) => { const val = parseFloat((e.target as HTMLInputElement).value); if (videoEl) { videoEl.currentTime = val; currentTime.set(val) } }}
      />
      <div class="flex items-center justify-between text-content-inverse text-xs mt-1">
        <div class="flex items-center gap-2">
          <button onclick={() => seekBy(-seekStep)} title="Atrás {seekStep}s (←)" class="hover:text-accent transition-colors p-1">
            <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M12.066 11.2a1 1 0 000 1.6l5.334 4A1 1 0 0019 16V8a1 1 0 00-1.6-.8l-5.333 4zM4.066 11.2a1 1 0 000 1.6l5.334 4A1 1 0 0011 16V8a1 1 0 00-1.6-.8l-5.334 4z"/></svg>
          </button>
          <button onclick={togglePlay} title="Play/Pausa (Espacio)" class="hover:text-accent transition-colors p-1">
            {#if videoEl?.paused === false}
              <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M10 9v6m4-6v6"/></svg>
            {:else}
              <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z"/></svg>
            {/if}
          </button>
          <button onclick={() => seekBy(seekStep)} title="Adelante {seekStep}s (→)" class="hover:text-accent transition-colors p-1">
            <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M11.933 12.8a1 1 0 000-1.6L6.6 7.2A1 1 0 005 8v8a1 1 0 001.6.8l5.333-4zM19.933 12.8a1 1 0 000-1.6l-5.333-4A1 1 0 0013 8v8a1 1 0 001.6.8l5.333-4z"/></svg>
          </button>
          <select bind:value={seekStep} title="Salto con flechas ← → (segundos)" class="bg-black/40 text-content-inverse text-[11px] rounded px-1 py-0.5 border border-white/20 outline-none cursor-pointer hover:bg-black/60 transition-colors">
            {#each SEEK_STEPS as n (n)}
              <option value={n}>{n}s</option>
            {/each}
          </select>
          <button onclick={() => { document.fullscreenElement ? document.exitFullscreen() : containerEl.requestFullscreen() }} title="Pantalla completa (F)" class="hover:text-accent transition-colors p-1">
            <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M4 8V4m0 0h4M4 4l5 5m11-1V4m0 0h-4m4 0l-5 5M4 16v4m0 0h4m-4 0l5-5m11 5l-5-5m5 5v-4m0 4h-4"/></svg>
          </button>
        </div>
        <div class="flex items-center gap-2">
          <select bind:value={playbackRate} title="Velocidad de reproducción" class="bg-black/40 text-content-inverse text-[11px] rounded px-1 py-0.5 border border-white/20 outline-none cursor-pointer hover:bg-black/60 transition-colors">
            {#each PLAYBACK_RATES as r (r)}
              <option value={r}>{rateLabel(r)}</option>
            {/each}
          </select>
          <span>{currentTimeDisplay}</span>
          <span class="text-content-muted">/</span>
          <span>{durationDisplay}</span>
        </div>
      </div>
    </div>
  {:else if $videoPath}
    <div class="flex items-center justify-center h-full text-content-dim">
      <p class="text-sm">Cargando video...</p>
    </div>
  {:else}
    <div class="flex items-center justify-center h-full text-content-dim">
      <div class="text-center p-8">
        <svg class="w-16 h-16 mx-auto mb-4 opacity-50" fill="none" stroke="currentColor" viewBox="0 0 24 24">
          <path stroke-linecap="round" stroke-linejoin="round" stroke-width="1.5" d="M15 10l4.553-2.276A1 1 0 0121 8.618v6.764a1 1 0 01-1.447.894L15 14M5 18h8a2 2 0 002-2V8a2 2 0 00-2-2H5a2 2 0 00-2 2v8a2 2 0 002 2z"/>
        </svg>
        <p>Abre un video para empezar</p>
        <p class="text-sm mt-1 opacity-60">Atajos: Espacio (Play/Pausa) | ← → ({seekStep}s) | F (Pantalla completa)</p>
      </div>
    </div>
  {/if}
</div>
