<script lang="ts">
  import { events, filteredEvents, selectedFilters, detalleFilterVals, showFavoritesOnly, selectedEventIds, toggleEventSelection, removeEvent, pruneDetalleFilterVals } from '../stores/eventStore'
  import { videoElement } from '../stores/videoRefStore'
  import { currentTime, isPlaying } from '../stores/videoStore'
  import { activeEventId, segmentEndTime, drawingOpen, presentationQueue, presentationIndex, stopPresentation, freezeActive } from '../stores/uiStore'
import { isLive } from '../stores/liveStore'
  import { saveEvent, removeEventPersist } from '../stores/persistence'
  import { confirm } from '@tauri-apps/plugin-dialog'
  import type { DetalleDef, TagEvent } from '../types'

  let { botoneraCodes, detalleDefs, panelWidth }: {
    botoneraCodes: { id: string; code: string; label: string; color: string; mode: string; detalles?: string }[]
    detalleDefs: DetalleDef[]
    panelWidth: number
  } = $props()

  let sortedCodes = $derived(
    [...botoneraCodes]
      .filter(lane => $filteredEvents.some(e => e.code === lane.code))
      .sort((a, b) => {
        const aIsVideo = a.mode === 'auto' || a.mode === 'manual'
        const bIsVideo = b.mode === 'auto' || b.mode === 'manual'
        if (aIsVideo && !bIsVideo) return -1
        if (!aIsVideo && bIsVideo) return 1
        return 0
      })
  )

  let sortFavoritesByTipo = $state(false)

  let favoriteEvents = $derived(
    $filteredEvents
      .filter(e => e.flagged)
      .slice()
      .sort((a, b) => {
        if (sortFavoritesByTipo) return compareFavoritesByTipo(a, b)
        const ao = a.fav_order ?? Number.MAX_SAFE_INTEGER
        const bo = b.fav_order ?? Number.MAX_SAFE_INTEGER
        if (ao !== bo) return ao - bo
        return a.start_time - b.start_time
      })
  )

  let favoritesTotalDuration = $derived(
    favoriteEvents.reduce((sum, e) => sum + (e.end_time - e.start_time), 0)
  )

  let hasSelectedFavorites = $derived(
    favoriteEvents.some(e => $selectedEventIds.has(e.id))
  )

  function compareFavoritesByTipo(a: TagEvent, b: TagEvent): number {
    const la = (a.label || a.code).toLocaleLowerCase('es')
    const lb = (b.label || b.code).toLocaleLowerCase('es')
    if (la !== lb) return la < lb ? -1 : 1
    const da = detalleSummary(a.detalle_values).toLocaleLowerCase('es')
    const db = detalleSummary(b.detalle_values).toLocaleLowerCase('es')
    if (da !== db) return da < db ? -1 : 1
    return a.start_time - b.start_time
  }

  function formatDuration(s: number): string {
    if (isNaN(s) || s <= 0) return '00:00'
    const h = Math.floor(s / 3600)
    const m = Math.floor((s % 3600) / 60)
    const sec = Math.floor(s % 60)
    if (h > 0) return `${h}:${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
    return `${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
  }

  // --- Reordenación de favoritos (arrastre con pointer events, sin HTML5 DnD) ---
  let dropTargetIndex = $state<number | null>(null)
  let favPointer = $state<{ id: string; fromIndex: number; startX: number; startY: number; moved: boolean } | null>(null)
  let suppressClick = false

  function onFavPointerDown(event: TagEvent, e: PointerEvent) {
    if (e.button !== 0) return
    if (sortFavoritesByTipo) return
    const index = favoriteEvents.findIndex(f => f.id === event.id)
    if (index < 0) return
    favPointer = { id: event.id, fromIndex: index, startX: e.clientX, startY: e.clientY, moved: false }
  }

  function onFavPointerMove(e: PointerEvent) {
    const st = favPointer
    if (!st) return
    if (!st.moved && Math.hypot(e.clientX - st.startX, e.clientY - st.startY) > 4) {
      st.moved = true
      suppressClick = true
      try { (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId) } catch {}
    }
    if (!st.moved) return
    dropTargetIndex = hitTestFavoriteIndex(e.clientY)
  }

  async function onFavPointerUp() {
    const st = favPointer
    if (!st || !st.moved) {
      if (st && !st.moved) favPointer = null
      return
    }
    favPointer = null
    const target = dropTargetIndex
    dropTargetIndex = null
    if (target === null || target === st.fromIndex) {
      setTimeout(() => { suppressClick = false }, 0)
      return
    }
    const ids = $selectedEventIds.has(st.id) ? [...$selectedEventIds] : undefined
    await applyFavoriteOrder(st.fromIndex, target, ids)
    setTimeout(() => { suppressClick = false }, 0)
  }

  function onFavPointerCancel() {
    favPointer = null
    dropTargetIndex = null
  }

  function hitTestFavoriteIndex(y: number): number | null {
    const rows = Array.from(listEl?.querySelectorAll<HTMLElement>('[data-fav-index]') ?? [])
    for (const r of rows) {
      const rect = r.getBoundingClientRect()
      if (y >= rect.top && y <= rect.bottom) return Number(r.dataset.favIndex)
    }
    if (rows.length > 0) {
      const firstRect = rows[0].getBoundingClientRect()
      const lastRect = rows[rows.length - 1].getBoundingClientRect()
      if (y < firstRect.top) return Number(rows[0].dataset.favIndex)
      if (y > lastRect.bottom) return Number(rows[rows.length - 1].dataset.favIndex)
    }
    return null
  }

  async function applyFavoriteOrder(from: number, target: number, ids?: string[]) {
    const order = favoriteEvents.slice()
    if (from < 0 || from >= order.length || target < 0 || from === target) return

    const movingIds = ids ?? [order[from].id]
    const moving = movingIds.map(id => order.find(e => e.id === id)).filter(Boolean) as TagEvent[]
    if (moving.length === 0) return

    const remaining = order.filter(e => !movingIds.includes(e.id))
    const insertAt = Math.min(target, remaining.length)
    remaining.splice(insertAt, 0, ...moving)

    for (let i = 0; i < remaining.length; i++) {
      if ((remaining[i].fav_order ?? null) !== i) {
        const updated = { ...remaining[i], fav_order: i }
        saveEvent(updated)
        events.update(list => list.map(ev => ev.id === updated.id ? { ...ev, fav_order: i } : ev))
      }
    }
  }

  async function moveFavorite(event: TagEvent, dir: -1 | 1) {
    if (sortFavoritesByTipo) return
    const ids = $selectedEventIds
    if (ids.size > 0 && ids.has(event.id)) {
      const order = favoriteEvents.slice()
      const selIndices = order.map((e, i) => ids.has(e.id) ? i : -1).filter(i => i >= 0).sort((a, b) => a - b)
      if (selIndices.length === 0) return
      if (dir === -1) {
        if (selIndices[0] === 0) return
        for (const idx of selIndices) {
          const tmp = order[idx]
          order[idx] = order[idx - 1]
          order[idx - 1] = tmp
        }
      } else {
        if (selIndices[selIndices.length - 1] === order.length - 1) return
        for (let i = selIndices.length - 1; i >= 0; i--) {
          const idx = selIndices[i]
          const tmp = order[idx]
          order[idx] = order[idx + 1]
          order[idx + 1] = tmp
        }
      }
      for (let i = 0; i < order.length; i++) {
        if ((order[i].fav_order ?? null) !== i) {
          const updated = { ...order[i], fav_order: i }
          saveEvent(updated)
          events.update(list => list.map(ev => ev.id === updated.id ? { ...ev, fav_order: i } : ev))
        }
      }
    } else {
      const from = favoriteEvents.findIndex(f => f.id === event.id)
      const to = from + dir
      if (from < 0 || to < 0 || to >= favoriteEvents.length) return
      const order = favoriteEvents.slice()
      const tmp = order[from]
      order[from] = order[to]
      order[to] = tmp
      for (let i = 0; i < order.length; i++) {
        if ((order[i].fav_order ?? null) !== i) {
          const updated = { ...order[i], fav_order: i }
          saveEvent(updated)
          events.update(list => list.map(ev => ev.id === updated.id ? { ...ev, fav_order: i } : ev))
        }
      }
    }
  }

  function startPresentation() {
    if (favoriteEvents.length === 0 || $isLive) return
    presentationQueue.set(favoriteEvents.map(ev => ev.id))
    presentationIndex.set(0)
    void handleEventClick(favoriteEvents[0])
  }

  let autoManualCodes = $derived(sortedCodes.filter(l => l.mode === 'auto' || l.mode === 'manual'))
  let etiquetaCodes = $derived(sortedCodes.filter(l => l.mode === 'etiqueta'))

  type Lane = { id: string; code: string; label: string; color: string; mode: string; detalles?: string; header?: boolean }

  let displayCodes = $derived.by<Lane[]>(() => {
    const result: Lane[] = autoManualCodes.map(l => ({ ...l }))
    if (favoriteEvents.length > 0) {
      result.push({ id: '__favorites__', code: '__favorites__', label: 'Favoritos', color: '#f59e0b', mode: 'auto' as const })
    }
    if (etiquetaCodes.length > 0) {
      result.push({ id: '__etiquetas__', code: '__etiquetas__', label: 'ETIQUETAS', color: '#8b5cf6', mode: 'etiqueta' as const, header: true })
      result.push(...etiquetaCodes.map(l => ({ ...l })))
    }
    return result
  })

  let listEl = $state<HTMLElement | null>(null)

  function setAllDetails(open: boolean) {
    if (!listEl) return
    listEl.querySelectorAll('details').forEach(d => { d.open = open })
  }

  function formatTime(s: number): string {
    if (isNaN(s)) return '00:00'
    const m = Math.floor(s / 60)
    const sec = Math.floor(s % 60)
    return `${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
  }

  function eventsForCode(code: string) {
    return $filteredEvents.filter(e => e.code === code).sort((a, b) => a.start_time - b.start_time)
  }

  function toggleAllEvents(lane: { code: string; id: string }) {
    const evs = lane.id === '__favorites__' ? favoriteEvents : eventsForCode(lane.code)
    if (evs.length === 0) return
    selectedEventIds.update(prev => {
      const next = new Set(prev)
      const allSelected = evs.every(e => next.has(e.id))
      for (const e of evs) {
        if (allSelected) next.delete(e.id)
        else next.add(e.id)
      }
      return next
    })
  }

  function detalleSummary(detalleValues: string | undefined): string {
    if (!detalleValues) return ''
    try {
      const map: Record<string, string> = JSON.parse(detalleValues)
      const parts: string[] = []
      for (const [defId, val] of Object.entries(map)) {
        const def = detalleDefs.find(d => d.id === defId)
        parts.push(`${def?.name ?? defId}: ${val}`)
      }
      return parts.join(', ')
    } catch { return '' }
  }

  async function handleEventClick(event: TagEvent) {
    activeEventId.set(event.id)
    currentTime.set(event.start_time)
    segmentEndTime.set(event.end_time)
    freezeActive.set(false)
    if (event.mode === 'etiqueta') {
      isPlaying.set(false)
      const el = $videoElement
      if (el) { el.currentTime = event.start_time; el.pause() }
    } else {
      isPlaying.set(true)
      const el = $videoElement
      if (el) {
        el.currentTime = event.start_time
        try { await el.play() } catch (err) { console.error('Error al reproducir segmento:', err) }
      }
    }
  }

  function getButtonDetalleDefIds(code: string): string[] {
    const lane = botoneraCodes?.find(l => l.code === code)
    if (!lane?.detalles) return []
    try { return JSON.parse(lane.detalles) } catch { return [] }
  }

  function getEditableDetalleDefs(event: TagEvent): DetalleDef[] {
    const ids = new Set<string>(getButtonDetalleDefIds(event.code))
    for (const defId of Object.keys(getDetalleValues(event))) ids.add(defId)
    return (detalleDefs ?? []).filter(d => ids.has(d.id))
  }

  function getDetalleValues(event: TagEvent): Record<string, string> {
    if (!event.detalle_values) return {}
    try { return JSON.parse(event.detalle_values) } catch { return {} }
  }

  async function setDetalleValue(event: TagEvent, defId: string, value: string | null) {
    const current = getDetalleValues(event)
    if (value === null) {
      delete current[defId]
    } else {
      current[defId] = value
    }
    const valuesStr = Object.keys(current).length > 0 ? JSON.stringify(current) : undefined
    const updated = { ...event, detalle_values: valuesStr }
    events.update(prev => prev.map(e => e.id === event.id ? updated : e))
    saveEvent(updated)
    detalleOpenEventId = null
  }

  function detalleOptions(sd: DetalleDef): string[] {
    try { return JSON.parse(sd.options) as string[] } catch { return [] }
  }

  let validDetalleValues = $derived(new Map(detalleDefs.map(sd => [sd.id, new Set(detalleOptions(sd))])))

  let detalleDefsLoaded = $state(false)
  $effect(() => {
    if (detalleDefs.length > 0) detalleDefsLoaded = true
    if (!detalleDefsLoaded) return
    pruneDetalleFilterVals(validDetalleValues)
  })

  function toggleDetalleValueFilter(defId: string, value: string) {
    const key = `${defId}:${value}`
    detalleFilterVals.update(prev => {
      const next = new Set(prev)
      if (next.has(key)) next.delete(key)
      else next.add(key)
      return next
    })
  }

  let detalleOpenEventId = $state<string | null>(null)
  let changeCodeOpenEventId = $state<string | null>(null)
  let commentOpenEventId = $state<string | null>(null)
  let commentDraft = $state('')

  async function toggleFlagged(event: TagEvent) {
    const updated = { ...event, flagged: !event.flagged }
    events.update(prev => prev.map(e => e.id === event.id ? updated : e))
    saveEvent(updated)
  }

  function openComment(event: TagEvent) {
    commentOpenEventId = event.id
    commentDraft = event.comment ?? ''
  }

  async function saveComment(event: TagEvent) {
    commentOpenEventId = null
    const updated = { ...event, comment: commentDraft || undefined }
    events.update(prev => prev.map(e => e.id === event.id ? updated : e))
    saveEvent(updated)
  }

  async function handleChangeCode(event: TagEvent, newCode: string) {
    const btn = botoneraCodes.find(b => b.code === newCode)
    if (!btn) return
    changeCodeOpenEventId = null
    const updated = { ...event, code: btn.code, label: btn.label || btn.code, color: btn.color }
    events.update(prev => prev.map(e => e.id === event.id ? updated : e))
    saveEvent(updated)
  }

  async function handleDeleteEvent(event: TagEvent, e: MouseEvent) {
    e.preventDefault()
    e.stopPropagation()
    detalleOpenEventId = null
    changeCodeOpenEventId = null
    commentOpenEventId = null
    if (!(await confirm(`¿Eliminar "${event.label}" (${formatTime(event.start_time)} – ${formatTime(event.end_time)})?\n\nEsta acción no se puede deshacer.`, { kind: 'warning' }))) return
    removeEvent(event.id)
    removeEventPersist(event.id)
    if ($activeEventId === event.id) {
      activeEventId.set(null)
      segmentEndTime.set(null)
    }
  }

</script>

<div
  class="h-full flex flex-col bg-surface-alt border-r border-border overflow-hidden flex-shrink-0"
  style="width: {panelWidth}px;"
>
  <div class="px-3 py-2 border-b border-border flex-shrink-0 space-y-1.5">
    <div class="flex items-center justify-between gap-2">
      <h3 class="text-xs font-semibold text-content-secondary uppercase tracking-wide whitespace-nowrap overflow-hidden text-ellipsis">Eventos</h3>
      <div class="flex items-center gap-0.5 flex-shrink-0">
        <button
          type="button"
          onclick={() => setAllDetails(true)}
          class="w-5 h-5 flex items-center justify-center rounded text-[11px] text-content-muted hover:text-content hover:bg-surface-raised transition-colors"
          title="Desplegar todos los grupos de eventos"
        >&#9660;</button>
        <button
          type="button"
          onclick={() => setAllDetails(false)}
          class="w-5 h-5 flex items-center justify-center rounded text-[11px] text-content-muted hover:text-content hover:bg-surface-raised transition-colors"
          title="Plegar todos los grupos de eventos"
        >&#9650;</button>
      </div>
    </div>
    {#if detalleDefs.length > 0}
      <div class="pt-1 border-t border-border-light text-[10px] space-y-0.5">
        {#each detalleDefs as sd}
          {@const opts = (() => { try { return JSON.parse(sd.options) as string[] } catch { return [] } })()}
          <div class="px-1">
            <div class="text-content-muted font-semibold uppercase tracking-wider mb-0.5 truncate">{sd.name}</div>
            <div class="flex flex-wrap gap-0.5">
              {#each opts as opt}
                <button
                  type="button"
                  onclick={() => toggleDetalleValueFilter(sd.id, opt)}
                  class="text-[9px] px-1.5 py-0.5 rounded-full border transition-all"
                  class:bg-purple-700={$detalleFilterVals.has(`${sd.id}:${opt}`)}
                  class:text-content-inverse={$detalleFilterVals.has(`${sd.id}:${opt}`)}
                  class:border-purple-700={$detalleFilterVals.has(`${sd.id}:${opt}`)}
                  class:text-content-dim={!$detalleFilterVals.has(`${sd.id}:${opt}`)}
                  class:border-border={!$detalleFilterVals.has(`${sd.id}:${opt}`)}
                >{opt}</button>
              {/each}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>

  {#if $activeEventId}
    {@const activeEv = $filteredEvents.find(e => e.id === $activeEventId)}
    <div class="flex items-center gap-2 px-2 py-1.5 bg-primary-dark/20 border-b border-primary-dark/40 flex-shrink-0">
      <span class="text-[10px] font-semibold text-primary-dark uppercase tracking-wide">Modo Evento</span>
      {#if activeEv}
        <span class="text-[10px] text-content truncate flex-1">
          <span class="w-1.5 h-1.5 rounded-full inline-block align-middle mr-1" style="background:{activeEv.color}"></span>
          {activeEv.label} · {formatTime(activeEv.start_time)}–{formatTime(activeEv.end_time)}
        </span>
      {/if}
      <button
        onclick={() => { activeEventId.set(null); segmentEndTime.set(null) }}
        class="flex-shrink-0 w-4 h-4 flex items-center justify-center rounded text-[10px] text-content-dim hover:text-content hover:bg-surface-raised transition-colors"
        title="Salir del modo evento"
      >✕</button>
    </div>
  {/if}
  <div class="flex-1 overflow-y-auto overflow-x-hidden" bind:this={listEl}>
    {#if botoneraCodes.length === 0}
      <div class="px-3 py-8 text-center text-xs text-content-muted">Sin botones en la botonera</div>
    {:else}
      {#each displayCodes as lane (lane.id)}
        {#if lane.header}
          <div class="sticky top-0 z-10 px-3 py-1.5 bg-surface-alt border-b border-border-light text-[10px] font-bold uppercase tracking-widest text-content-muted">ETIQUETAS</div>
        {:else}
          {@const laneEvents = lane.id === '__favorites__' ? favoriteEvents : eventsForCode(lane.code)}
          <details class="border-b border-border-light">
            <summary
              onclick={(e) => {
                const target = e.target as HTMLElement
                if (target.closest('.group-select-btn')) {
                  e.preventDefault()
                  e.stopPropagation()
                  toggleAllEvents(lane)
                }
              }}
              class="flex items-center gap-2 px-3 py-1.5 cursor-pointer hover:bg-surface-raised text-sm text-content sticky top-0 bg-surface-alt"
            >
              <span class="text-xs text-content-muted flex-shrink-0 w-4">{laneEvents.length}</span>
              <button
                type="button"
                class="group-select-btn flex-shrink-0 text-xs hover:scale-110 transition-transform"
                title={laneEvents.length > 0 && laneEvents.every(e => $selectedEventIds.has(e.id)) ? 'Deseleccionar todos los eventos de este grupo' : 'Seleccionar todos los eventos de este grupo para exportar'}
              >
                {#if laneEvents.length > 0 && laneEvents.every(e => $selectedEventIds.has(e.id))}
                  <span class="text-blue-400">☑</span>
                {:else}
                  <span class="text-gray-600">☐</span>
                {/if}
              </button>
              <span class="w-2 h-2 rounded-full flex-shrink-0" style="background:{lane.color}"></span>
              <span class="flex-1 truncate">{lane.label}</span>
              {#if lane.id === '__favorites__' && favoritesTotalDuration > 0}
                <span class="flex-shrink-0 text-[10px] px-1.5 py-0.5 rounded bg-yellow-500/15 text-yellow-500 font-medium tabular-nums" title="Duración total de favoritos">
                  {formatDuration(favoritesTotalDuration)}
                </span>
              {/if}
              {#if lane.id === '__favorites__'}
                <button
                  type="button"
                  onclick={(e) => { e.stopPropagation(); sortFavoritesByTipo = !sortFavoritesByTipo }}
                  class={`flex-shrink-0 text-[9px] px-1.5 py-0.5 rounded border font-medium transition-colors${sortFavoritesByTipo ? ' bg-purple-700 border-purple-700 text-white' : ' border-border text-content-dim hover:text-content'}`}
                  title={sortFavoritesByTipo ? 'Ordenado por tipo de evento y detalle. Clic para volver al orden manual' : 'Ordenar favoritos por tipo de evento y luego por detalle'}
                >⇅ Tipo</button>
              {/if}
              {#if lane.id === '__favorites__' && hasSelectedFavorites && !sortFavoritesByTipo}
                {@const firstSel = favoriteEvents.find(e => $selectedEventIds.has(e.id))}
                {@const lastSelIdx = (() => { for (let i = favoriteEvents.length - 1; i >= 0; i--) { if ($selectedEventIds.has(favoriteEvents[i].id)) return i } return -1 })()}
                {#if firstSel}
                  <span class="flex items-center gap-px flex-shrink-0">
                    <button
                      type="button"
                      onclick={(e) => { e.stopPropagation(); moveFavorite(firstSel, -1) }}
                      disabled={favoriteEvents.findIndex(e => $selectedEventIds.has(e.id)) === 0}
                      class="text-[9px] text-content-dim hover:text-content disabled:opacity-20 transition-colors px-0.5"
                      title="Subir seleccionados"
                    >▲</button>
                    <button
                      type="button"
                      onclick={(e) => { e.stopPropagation(); moveFavorite(firstSel, 1) }}
                      disabled={lastSelIdx === favoriteEvents.length - 1}
                      class="text-[9px] text-content-dim hover:text-content disabled:opacity-20 transition-colors px-0.5"
                      title="Bajar seleccionados"
                    >▼</button>
                  </span>
                {/if}
              {/if}
              {#if lane.id === '__favorites__'}
                {#if $presentationQueue}
                  <button
                    type="button"
                    class="present-fav-btn flex-shrink-0 text-[10px] px-1.5 py-0.5 rounded bg-red-600 text-white hover:bg-red-500 font-medium transition-colors"
                    onclick={(e) => { e.stopPropagation(); stopPresentation() }}
                    title="Detener la presentación"
                  >■ Detener</button>
                {:else}
                  <button
                    type="button"
                    class="present-fav-btn flex-shrink-0 text-[10px] px-1.5 py-0.5 rounded bg-yellow-500/20 text-yellow-500 hover:bg-yellow-500 hover:text-black font-medium transition-colors"
                    class:opacity-40={$isLive}
                    title={$isLive ? 'No disponible durante el directo' : 'Reproducir los favoritos en orden, uno tras otro'}
                    onclick={(e) => { e.stopPropagation(); startPresentation() }}
                  >▶ Presentar</button>
                {/if}
              {/if}
            </summary>
          {#if laneEvents.length === 0}
            <div class="px-8 py-1.5 text-xs text-content-muted">Sin eventos</div>
          {:else}
            {#each laneEvents as event, idx}
              <div
                role="button"
                tabindex="0"
                onclick={() => { if (suppressClick) { suppressClick = false; return } handleEventClick(event) }}
                onkeydown={(e) => { if (e.key === 'Enter') handleEventClick(event) }}
                data-fav-index={lane.id === '__favorites__' ? idx : undefined}
                onpointerdown={lane.id === '__favorites__' && !sortFavoritesByTipo ? (e) => onFavPointerDown(event, e) : undefined}
                onpointermove={lane.id === '__favorites__' && !sortFavoritesByTipo ? onFavPointerMove : undefined}
                onpointerup={lane.id === '__favorites__' && !sortFavoritesByTipo ? onFavPointerUp : undefined}
                onpointercancel={lane.id === '__favorites__' && !sortFavoritesByTipo ? onFavPointerCancel : undefined}
                class={`flex items-center gap-1.5 px-8 py-1 hover:bg-surface-raised cursor-pointer border-b border-border-light last:border-b-0${$selectedEventIds.has(event.id) ? ' bg-surface-raised' : ''}${$activeEventId === event.id ? ' ring-1 ring-inset ring-primary-dark bg-primary-dark/10' : ''}${dropTargetIndex === idx && favPointer?.moved && favPointer.id !== event.id ? ' border-t-2 border-t-blue-400' : ''}${favPointer?.id === event.id && favPointer.moved ? ' opacity-40 cursor-grabbing select-none' : ''}`}
              >
                <button
                  onclick={(e) => { e.stopPropagation(); toggleEventSelection(event.id) }}
                  class="flex-shrink-0 text-xs hover:scale-110 transition-transform"
                  title={$selectedEventIds.has(event.id) ? 'Deseleccionar' : 'Seleccionar para exportar'}
                >
                  {#if $selectedEventIds.has(event.id)}
                    <span class="text-blue-400">●</span>
                  {:else}
                    <span class="text-gray-600">○</span>
                  {/if}
                </button>
                <button
                  onclick={(e) => { e.stopPropagation(); toggleFlagged(event) }}
                  class="flex-shrink-0 text-[11px] hover:scale-110 transition-transform"
                  title={event.flagged ? 'Quitar de favoritos' : 'Marcar como favorito'}
                >
                  {#if event.flagged}
                    <span class="text-yellow-400">★</span>
                  {:else}
                    <span class="text-gray-600">☆</span>
                  {/if}
                </button>
                {#if lane.id === '__favorites__' && !sortFavoritesByTipo}
                  <span class="flex flex-col items-center flex-shrink-0 leading-none gap-px">
                    <button
                      type="button"
                      onclick={(e) => { e.stopPropagation(); moveFavorite(event, -1) }}
                      disabled={idx === 0}
                      class="text-[8px] text-content-dim hover:text-content disabled:opacity-20 transition-colors px-0.5"
                      title="Subir en la lista de favoritos"
                    >▲</button>
                    <button
                      type="button"
                      onclick={(e) => { e.stopPropagation(); moveFavorite(event, 1) }}
                      disabled={idx === favoriteEvents.length - 1}
                      class="text-[8px] text-content-dim hover:text-content disabled:opacity-20 transition-colors px-0.5"
                      title="Bajar en la lista de favoritos"
                    >▼</button>
                  </span>
                {/if}
                <span class="text-[10px] text-content-muted w-4 flex-shrink-0 text-right">{idx + 1}</span>
                <div class="flex-1 min-w-0">
                  <div class="text-[10px] text-content-dim truncate">
                    <span class="font-medium text-content-secondary">{event.code}</span> · {formatTime(event.start_time)} – {formatTime(event.end_time)}
                  </div>
                  {#if event.detalle_values}
                    <div class="text-[9px] text-purple-400 truncate mt-0.5">
                      {detalleSummary(event.detalle_values)}
                    </div>
                  {/if}
                  {#if event.comment}
                    <div class="text-[8px] text-blue-400 truncate mt-0.5 italic">"{event.comment}"</div>
                  {/if}
                </div>
                {#if getEditableDetalleDefs(event).length > 0}
                  {@const stDefs = getEditableDetalleDefs(event)}
                  <div class="relative flex-shrink-0">
                    <button
                      onclick={(e) => { e.stopPropagation(); detalleOpenEventId = detalleOpenEventId === event.id ? null : event.id }}
                      class="text-[9px] px-1 rounded bg-surface-raised hover:bg-surface-hover text-content-secondary whitespace-nowrap leading-tight"
                    >{Object.keys(getDetalleValues(event)).length > 0 ? 'S' : '+'}</button>
                    {#if detalleOpenEventId === event.id}
                      <div class="absolute right-0 top-full mt-0.5 bg-surface-raised rounded shadow-lg border border-border z-50 py-1 min-w-[120px]">
                        {#each stDefs as sd (sd.id)}
                          {@const opts = detalleOptions(sd)}
                          {@const sv = getDetalleValues(event)}
                          <div class="px-2 py-0.5 text-[9px] text-content-dim font-semibold uppercase tracking-wider">{sd.name}</div>
                          {#each opts as opt}
                            <button
                              onclick={(e) => { e.stopPropagation(); setDetalleValue(event, sd.id, opt) }}
                              class="block w-full text-left px-2 py-0.5 text-[10px] text-content hover:bg-surface-hover whitespace-nowrap"
                              class:font-semibold={sv[sd.id] === opt}
                            >{opt}</button>
                          {/each}
                          {#if sv[sd.id]}
                            <button
                              onclick={(e) => { e.stopPropagation(); setDetalleValue(event, sd.id, null) }}
                              class="block w-full text-left px-2 py-0.5 text-[10px] text-red-400 hover:bg-surface-hover whitespace-nowrap"
                            >Quitar {sd.name}</button>
                          {/if}
                        {/each}
                      </div>
                    {/if}
                  </div>
                {/if}
                {#if $activeEventId === event.id && event.mode !== 'etiqueta'}
                  <button
                    onclick={(e) => { e.stopPropagation(); drawingOpen.set(true) }}
                    class="flex-shrink-0 text-[10px] px-1 rounded bg-surface-raised hover:bg-surface-hover text-content-secondary whitespace-nowrap leading-tight"
                    title="Dibujar sobre el visor"
                    class:bg-primary-dark={$drawingOpen}
                    class:text-content-inverse={$drawingOpen}
                  >✏️</button>
                {/if}
                <div class="relative flex-shrink-0">
                  <button
                    onclick={(e) => { e.stopPropagation(); commentOpenEventId === event.id ? saveComment(event) : openComment(event) }}
                    class="text-[9px] px-1 rounded bg-surface-raised hover:bg-surface-hover text-content-secondary whitespace-nowrap leading-tight"
                    title={event.comment ? 'Editar comentario' : 'Añadir comentario'}
                  >{event.comment ? '✎' : '💬'}</button>
                  {#if commentOpenEventId === event.id}
                    <div role="presentation" class="absolute right-0 top-full mt-0.5 bg-surface-raised rounded shadow-lg border border-border z-50 p-2 min-w-[160px]" onclick={(e) => e.stopPropagation()}>
                      <textarea
                        bind:value={commentDraft}
                        class="w-full bg-surface-raised text-content text-[10px] rounded px-1.5 py-1 border border-border resize-none"
                        rows="3"
                        placeholder="Escribe un comentario..."
                      ></textarea>
                      <div class="flex gap-1 mt-1">
                        <button onclick={() => saveComment(event)} class="text-[9px] px-2 py-0.5 bg-primary-dark hover:bg-primary text-content-inverse rounded">Guardar</button>
                        <button onclick={() => commentOpenEventId = null} class="text-[9px] px-2 py-0.5 bg-surface-raised hover:bg-surface-hover text-content-secondary rounded">Cancelar</button>
                      </div>
                    </div>
                  {/if}
                </div>
                <div class="relative flex-shrink-0">
                  <button
                    onclick={(e) => { e.stopPropagation(); changeCodeOpenEventId = changeCodeOpenEventId === event.id ? null : event.id }}
                    class="text-[9px] px-1 rounded bg-surface-raised hover:bg-surface-hover text-content-secondary whitespace-nowrap leading-tight"
                    title="Cambiar etiqueta"
                  >⇄</button>
                  {#if changeCodeOpenEventId === event.id}
                    <div class="absolute right-0 top-full mt-0.5 bg-surface-raised rounded shadow-lg border border-border z-50 py-1 min-w-[100px]">
                      {#each botoneraCodes as bc}
                        <button
                          onclick={(e) => { e.stopPropagation(); handleChangeCode(event, bc.code) }}
                          class="flex items-center gap-1.5 w-full text-left px-2 py-0.5 text-[10px] text-content hover:bg-surface-hover whitespace-nowrap"
                          class:font-semibold={event.code === bc.code}
                        >
                          <span class="w-1.5 h-1.5 rounded-full flex-shrink-0" style="background:{bc.color}"></span>
                          {bc.label || bc.code}
                        </button>
                      {/each}
                    </div>
                  {/if}
                </div>
                <button
                  onclick={(e) => handleDeleteEvent(event, e)}
                  class="flex-shrink-0 text-[9px] px-1 rounded bg-surface-raised hover:bg-red-600 hover:text-white text-content-secondary whitespace-nowrap leading-tight transition-colors"
                  title="Eliminar evento"
                >🗑</button>
              </div>
            {/each}
          {/if}
          </details>
        {/if}
      {/each}
    {/if}
  </div>
</div>
