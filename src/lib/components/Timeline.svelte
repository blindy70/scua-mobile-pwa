<script lang="ts">
  import { events, filteredEvents, selectedEventIds, toggleEventSelection, removeEvent } from '../stores/eventStore'
  import { videoDuration, currentTime, isPlaying } from '../stores/videoStore'
  import { videoElement } from '../stores/videoRefStore'
  import { activeEventId, segmentEndTime } from '../stores/uiStore'
  import { isLive } from '../stores/liveStore'
  import { confirm } from '@tauri-apps/plugin-dialog'
  import { saveEvent, removeEventPersist } from '../stores/persistence'
  import { timelineZoom } from '../stores/timelineStore'
  import type { TagEvent } from '../types'
  import { get } from 'svelte/store'

  let { codeFilters }: {
    codeFilters?: { id: string; code: string; label: string; color: string; mode: string; detalles?: string }[]
  } = $props()

  let zoom = $state(get(timelineZoom))

  $effect(() => {
    const v = $timelineZoom
    if (v !== zoom) zoom = v
  })
  let dragEventId = $state<string | null>(null)
  let dragEdge = $state<'start' | 'end' | null>(null)
  let containerEl = $state<HTMLDivElement | null>(null)
  let contentEl = $state<HTMLDivElement | null>(null)
  let visibleWidth = $state(800)
  let isDraggingPlayhead = $state(false)
  let rulerEl = $state<HTMLDivElement | null>(null)

  function formatTime(s: number): string {
    if (isNaN(s)) return '00:00'
    const m = Math.floor(s / 60)
    const sec = Math.floor(s % 60)
    return `${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
  }

  $effect(() => {
    if (!contentEl) return
    const ro = new ResizeObserver(([entry]) => {
      visibleWidth = entry.contentRect.width
    })
    ro.observe(contentEl)
    visibleWidth = contentEl.clientWidth
    return () => ro.disconnect()
  })

  function pxPerSecond(): number {
    if (!$videoDuration || $videoDuration <= 0) return 10
    return (visibleWidth / $videoDuration) * zoom
  }

  function totalWidth(): number {
    return $videoDuration * pxPerSecond()
  }

  function seekToClientX(clientX: number) {
    if ($isLive || !rulerEl) return
    const rect = rulerEl.getBoundingClientRect()
    const x = clientX - rect.left
    const time = Math.max(0, Math.min($videoDuration, x / pxPerSecond()))
    currentTime.set(time)
    const el = $videoElement
    if (el) el.currentTime = time
  }

  function handleRulerPointerDown(e: PointerEvent) {
    if ($isLive) return
    e.preventDefault()
    isDraggingPlayhead = true
    seekToClientX(e.clientX)
  }

  function handleGlobalPointerMove(e: PointerEvent) {
    if (isDraggingPlayhead) {
      seekToClientX(e.clientX)
      return
    }
    if (!dragEventId || !dragEdge || !rulerEl) return

    const rect = rulerEl.getBoundingClientRect()
    const x = e.clientX - rect.left
    const newTime = Math.max(0, Math.min($videoDuration, x / pxPerSecond()))

    const ev = $filteredEvents.find(ev => ev.id === dragEventId)
    if (!ev || ev.mode === 'etiqueta') return

    const currentEvents = [...$events]
    const idx = currentEvents.findIndex(ev => ev.id === dragEventId)
    if (idx === -1) return

    currentTime.set(newTime)
    const videoEl = $videoElement
    if (videoEl) { videoEl.currentTime = newTime }

    if (dragEdge === 'start') {
      if (newTime < ev.end_time - 0.5) {
        currentEvents[idx] = { ...ev, start_time: Math.round(newTime * 10) / 10 }
      }
    } else {
      if (newTime > ev.start_time + 0.5) {
        currentEvents[idx] = { ...ev, end_time: Math.round(newTime * 10) / 10 }
      }
    }

    events.set(currentEvents)
  }

  function handleGlobalPointerUp() {
    isDraggingPlayhead = false
    if (dragEventId) {
      const ev = $events.find(ev => ev.id === dragEventId)
      if (ev) {
        saveEvent(ev)
      }
    }
    dragEventId = null
    dragEdge = null
  }

  let laneCodes = $derived.by(() => {
    return (codeFilters ?? [])
      .filter(l => l.mode === 'auto' || l.mode === 'manual')
      .sort((a, b) => a.code.localeCompare(b.code))
  })

  function eventsForCode(code: string): TagEvent[] {
    return $filteredEvents.filter(e => e.code === code && e.mode !== 'etiqueta')
  }

  async function handleMarkerClick(event: TagEvent, e: MouseEvent) {
    if (dragEventId || isDraggingPlayhead) return

    if (e.shiftKey) {
      e.stopPropagation()
      toggleEventSelection(event.id)
      return
    }
    if ($isLive) {
      // En directo no se puede saltar en el tiempo: solo resaltar el evento activo
      e.stopPropagation()
      activeEventId.set(event.id)
      return
    }
    e.stopPropagation()
    currentTime.set(event.start_time)
    if (event.mode === 'etiqueta') {
      isPlaying.set(false)
      const el = $videoElement
      if (el) { el.currentTime = event.start_time; el.pause() }
    } else {
      isPlaying.set(true)
      activeEventId.set(event.id)
      segmentEndTime.set(event.end_time)
      const el = $videoElement
      if (el) {
        el.currentTime = event.start_time
        try { await el.play() } catch (err) { console.error('Error al reproducir segmento:', err) }
      }
    }
  }

  async function playSegment(event: TagEvent) {
    if ($isLive || event.mode === 'etiqueta') return
    isPlaying.set(true)
    activeEventId.set(event.id)
    segmentEndTime.set(event.end_time)
    const el = $videoElement
    if (el) {
      el.currentTime = event.start_time
      try {
        await el.play()
      } catch (e) {
        console.error('Error al reproducir segmento:', e)
      }
    }
    currentTime.set(event.start_time)
  }

  async function handleMarkerDelete(event: TagEvent, e: MouseEvent) {
    e.preventDefault()
    e.stopPropagation()
    if (!(await confirm(`¿Eliminar "${event.label}"?`))) return
    removeEvent(event.id)
    removeEventPersist(event.id)
  }

  function startEdgeDrag(event: TagEvent, edge: 'start' | 'end', e: MouseEvent) {
    if ($isLive) return
    e.preventDefault()
    e.stopPropagation()
    dragEventId = event.id
    dragEdge = edge
  }

  let selectedCount = $derived($selectedEventIds.size)

  function getEventCountText(): string {
    const total = $filteredEvents.length
    if (selectedCount > 0 && selectedCount < total) return `${selectedCount}/${total}`
    return `${total}`
  }

  function eventBarLeft(event: TagEvent): string {
    return `${event.start_time * pxPerSecond()}px`
  }

  function eventBarWidth(event: TagEvent): string {
    const dur = event.end_time - event.start_time
    return `${Math.max(dur * pxPerSecond(), 4)}px`
  }

  let playheadPos = $derived(`${$currentTime * pxPerSecond()}px`)

  // En directo, la vista sigue al cabezal automáticamente
  $effect(() => {
    if (!$isLive || !containerEl || !contentEl) return
    const x = $currentTime * pxPerSecond()
    const viewWidth = containerEl.clientWidth - 90
    const viewLeft = containerEl.scrollLeft
    if (x > viewLeft + viewWidth - 150 || x < viewLeft) {
      containerEl.scrollLeft = Math.max(0, x - viewWidth * 0.7)
    }
  })

  interface TickMark {
    time: number
    label: string
    isMajor: boolean
  }

  let ticks = $derived.by<TickMark[]>(() => {
    const dur = $videoDuration
    if (!dur || dur <= 0) return []
    const result: TickMark[] = []
    const totalSec = Math.ceil(dur)
    for (let t = 0; t <= totalSec; t += 10) {
      const secs = t % 60
      const mins = Math.floor(t / 60)
      result.push({
        time: t,
        label: secs === 0 ? `${mins}:${String(secs).padStart(2, '0')}` : '',
        isMajor: secs === 0,
      })
    }
    return result
  })
</script>

<svelte:window onpointermove={handleGlobalPointerMove} onpointerup={handleGlobalPointerUp} />

<div class="h-full flex flex-col select-none">
  <div class="flex items-center justify-between px-3 py-0.5 border-b border-border flex-shrink-0">
    <div class="flex items-center gap-2">
      <h3 class="text-xs font-semibold text-content uppercase tracking-wide">
        Timeline <span class="text-content-dim font-normal normal-case">({getEventCountText()})</span>
      </h3>
      {#if $activeEventId}
        {@const ev = $filteredEvents.find(e => e.id === $activeEventId)}
        {#if ev}
          <button
            onclick={() => playSegment(ev)}
            class="flex items-center gap-1 px-2 py-0.5 bg-primary hover:bg-primary-hover text-content-inverse text-xs rounded transition-colors"
          >
            <svg class="w-3 h-3" fill="currentColor" viewBox="0 0 24 24">
              <path d="M8 5v14l11-7z" />
            </svg>
            {ev.label}
          </button>
        {/if}
      {/if}
    </div>
    <div class="flex items-center gap-1.5">
      <span class="text-[10px] text-content-muted w-3 text-right">{zoom}x</span>
      <input
        type="range"
        min="1"
        max="20"
        step="1"
        value={zoom}
        oninput={(e) => {
          const v = Number((e.currentTarget as HTMLInputElement).value)
          zoom = v
          timelineZoom.set(v)
        }}
        class="w-16 h-1 accent-primary"
        title="Zoom"
      />
    </div>
  </div>

  <div class="flex-1 overflow-y-auto overflow-x-auto" bind:this={containerEl} role="presentation" onclick={(e) => { if (!rulerEl?.contains(e.target as Node)) activeEventId.set(null) }} onkeydown={() => {}}>
    <div class="relative" style="min-width: 100%;" bind:this={contentEl}>
      <div
        class="absolute top-0 w-0.5 bg-surface-video z-30 pointer-events-none"
        style="left: calc(90px + {playheadPos}); bottom: 0;"
      ></div>

      <div class="flex items-stretch border-b border-border flex-shrink-0" style="height: 24px;">
        <div class="flex-shrink-0 bg-surface-alt" style="width: 90px;"></div>
        <div class="relative flex-1" style="min-width: 0;">
          <div
            class="relative"
            style="width: {Math.max(totalWidth(), 100)}px; height: 24px;"
            bind:this={rulerEl}
          >
            {#each ticks as tick (tick.time)}
              <div
                class="absolute top-0"
                style="left: {tick.time * pxPerSecond()}px;"
              >
                {#if tick.isMajor}
                  <div class="absolute top-0 w-px h-full bg-content"></div>
                  <span class="absolute top-0.5 -translate-x-1/2 text-[9px] text-content-dim whitespace-nowrap">{tick.label}</span>
                {:else}
                  <div class="absolute top-0 w-px h-2 bg-content-dim"></div>
                {/if}
              </div>
            {/each}
            <div
              class="absolute top-0 bottom-0 z-10 w-full cursor-pointer"
              role="presentation"
              onpointerdown={handleRulerPointerDown}
              onclick={(e) => e.stopPropagation()}
            ></div>
          </div>
        </div>
      </div>

      {#if !codeFilters?.some(f => f.mode === 'auto' || f.mode === 'manual')}
        <div class="flex items-center justify-center h-12 text-xs text-content-muted">
          Configura botones en la botonera para ver las pistas
        </div>
      {:else}
        {#each codeFilters as lane (lane.id)}
          {#if lane.mode === 'auto' || lane.mode === 'manual'}
            {@const laneEvents = eventsForCode(lane.code)}
            <div class="flex items-stretch border-b border-border-light last:border-b-0" style="height: 16px;">
              <div class="flex items-center gap-1.5 px-2 flex-shrink-0 bg-surface-alt" style="width: 90px;">
                <span class="w-2 h-2 rounded-full flex-shrink-0" style="background: {lane.color}"></span>
                <span class="text-[11px] text-content-secondary truncate leading-none">{lane.code}</span>
              </div>
              <div class="relative flex-1" style="min-width: 0;">
                <div class="absolute inset-0" style="width: {Math.max(totalWidth(), 100)}px;">
                  <div class="absolute top-1/2 left-0 right-0 h-0.5 -translate-y-1/2 bg-surface-raised"></div>
                  {#each laneEvents as event (event.id)}
                    <div
                      class="absolute top-1/2 -translate-y-1/2 z-10"
                      style="left: {eventBarLeft(event)}; width: {eventBarWidth(event)}; height: 8px;"
                    >
                      <div
                        class="relative w-full h-full rounded-sm cursor-pointer opacity-80 hover:opacity-100 transition-opacity"
                        style="background: {event.color};"
                        class:ring-1={$selectedEventIds.has(event.id) && event.id !== $activeEventId}
                        class:ring-2={event.id === $activeEventId}
                        class:ring-blue-300={event.id === $activeEventId}
                        class:ring-white={$selectedEventIds.has(event.id) && event.id !== $activeEventId}
                        role="button"
                        tabindex="0"
                        onclick={(e) => handleMarkerClick(event, e)}
                        onkeydown={(e) => { if (e.key === 'Enter') handleMarkerClick(event, e as unknown as MouseEvent) }}
                        oncontextmenu={(e) => handleMarkerDelete(event, e)}
                        title="{event.label}: {formatTime(event.start_time)} - {formatTime(event.end_time)}"
                      >
                        <div
                          class="absolute left-0 top-0 bottom-0 w-1.5 cursor-col-resize -translate-x-1/2"
                          role="presentation"
                          onmousedown={(e) => startEdgeDrag(event, 'start', e)}
                        ></div>
                        <div
                          class="absolute right-0 top-0 bottom-0 w-1.5 cursor-col-resize translate-x-1/2"
                          role="presentation"
                          onmousedown={(e) => startEdgeDrag(event, 'end', e)}
                        ></div>
                      </div>
                    </div>
                  {/each}
                </div>
              </div>
            </div>
          {/if}
        {/each}
      {/if}
    </div>
  </div>
</div>
