<script lang="ts">
  import { invoke } from '@tauri-apps/api/core'
  import { videoPath, videoDuration, currentTime, isPlaying, volume } from '../stores/videoStore'
  import { videoElement } from '../stores/videoRefStore'
  import { segmentEndTime, activeEventId } from '../stores/uiStore'
  import { filteredEvents } from '../stores/eventStore'

  let videoEl = $state<HTMLVideoElement | null>(null)
  let containerEl: HTMLDivElement

  let showControls = $state(true)
  let controlsTimer: ReturnType<typeof setTimeout>
  let videoUrl = $state('')
  let loadError = $state('')

  $effect(() => {
    if (videoEl) videoElement.set(videoEl)
  })

  $effect(() => {
    if (!videoEl) return
    const unsubTime = currentTime.subscribe(t => {
      if (videoEl && Math.abs(videoEl.currentTime - t) > 0.1) {
        videoEl.currentTime = t
      }
    })
    const unsubPlay = isPlaying.subscribe(p => {
      if (!videoEl) return
      if (p) videoEl.play()
      else videoEl.pause()
    })
    const unsubVol = volume.subscribe(v => { if (videoEl) videoEl.volume = v })
    return () => { unsubTime(); unsubPlay(); unsubVol() }
  })

  $effect(() => {
    if (!videoEl) return
    const segEnd = $segmentEndTime
    if (segEnd === null) return
    const el = videoEl
    const check = () => {
      if (el.currentTime >= segEnd) {
        el.currentTime = segEnd
        currentTime.set(segEnd)
        el.pause()
        isPlaying.set(false)
        segmentEndTime.set(null)
      }
    }
    const timer = setInterval(check, 50)
    return () => clearInterval(timer)
  })

  $effect(() => {
    const path = $videoPath
    videoUrl = ''
    loadError = ''
    if (!path) return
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

  function handleTimeUpdate() {
    if (!videoEl) return
    currentTime.set(videoEl.currentTime)
    if (videoEl.duration && !isNaN(videoEl.duration)) {
      videoDuration.set(videoEl.duration)
    }
    const segEnd = $segmentEndTime
    if (segEnd !== null && videoEl.currentTime >= segEnd) {
      videoEl.currentTime = segEnd
      currentTime.set(segEnd)
      videoEl.pause()
      isPlaying.set(false)
      segmentEndTime.set(null)
    }
  }

  function handlePlay() { isPlaying.set(true) }
  function handlePause() { isPlaying.set(false) }

  function togglePlay() {
    if (!videoEl) return
    if (videoEl.paused) videoEl.play(); else videoEl.pause()
  }

  function handleKeydown(e: KeyboardEvent) {
    if (!videoEl) return
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return
    switch (e.code) {
      case 'Space': e.preventDefault(); togglePlay(); break
      case 'ArrowLeft': e.preventDefault(); videoEl.currentTime = Math.max(0, videoEl.currentTime - 5); break
      case 'ArrowRight': e.preventDefault(); videoEl.currentTime = Math.min(videoEl.duration, videoEl.currentTime + 5); break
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
  {#if loadError}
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
      onloadedmetadata={handleTimeUpdate}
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
          <button onclick={() => { if (videoEl) videoEl.currentTime = Math.max(0, videoEl.currentTime - 5) }} title="Atrás 5s (←)" class="hover:text-accent transition-colors p-1">
            <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M12.066 11.2a1 1 0 000 1.6l5.334 4A1 1 0 0019 16V8a1 1 0 00-1.6-.8l-5.333 4zM4.066 11.2a1 1 0 000 1.6l5.334 4A1 1 0 0011 16V8a1 1 0 00-1.6-.8l-5.334 4z"/></svg>
          </button>
          <button onclick={togglePlay} title="Play/Pausa (Espacio)" class="hover:text-accent transition-colors p-1">
            {#if videoEl?.paused === false}
              <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M10 9v6m4-6v6"/></svg>
            {:else}
              <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M14.752 11.168l-3.197-2.132A1 1 0 0010 9.87v4.263a1 1 0 001.555.832l3.197-2.132a1 1 0 000-1.664z"/></svg>
            {/if}
          </button>
          <button onclick={() => { if (videoEl) videoEl.currentTime = Math.min(videoEl.duration, videoEl.currentTime + 5) }} title="Adelante 5s (→)" class="hover:text-accent transition-colors p-1">
            <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M11.933 12.8a1 1 0 000-1.6L6.6 7.2A1 1 0 005 8v8a1 1 0 001.6.8l5.333-4zM19.933 12.8a1 1 0 000-1.6l-5.333-4A1 1 0 0013 8v8a1 1 0 001.6.8l5.333-4z"/></svg>
          </button>
          <button onclick={() => { document.fullscreenElement ? document.exitFullscreen() : containerEl.requestFullscreen() }} title="Pantalla completa (F)" class="hover:text-accent transition-colors p-1">
            <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M4 8V4m0 0h4M4 4l5 5m11-1V4m0 0h-4m4 0l-5 5M4 16v4m0 0h4m-4 0l5-5m11 5l-5-5m5 5v-4m0 4h-4"/></svg>
          </button>
        </div>
        <div class="flex items-center gap-2">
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
        <p class="text-sm mt-1 opacity-60">Atajos: Espacio (Play/Pausa) | ← → (5s) | F (Pantalla completa)</p>
      </div>
    </div>
  {/if}
</div>
