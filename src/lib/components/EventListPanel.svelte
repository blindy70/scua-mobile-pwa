<script lang="ts">
  import { events, filteredEvents, selectedFilters, detalleFilterVals, showFavoritesOnly, selectedEventIds, toggleEventSelection } from '../stores/eventStore'
  import { videoElement } from '../stores/videoRefStore'
  import { currentTime, isPlaying } from '../stores/videoStore'
  import { activeEventId, segmentEndTime, drawingOpen } from '../stores/uiStore'
  import { saveEvent } from '../stores/persistence'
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

  let favoriteEvents = $derived($filteredEvents.filter(e => e.flagged))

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

  function getDetalleDefsForEvent(code: string): DetalleDef[] {
    const ids = getButtonDetalleDefIds(code)
    return (detalleDefs ?? []).filter(d => ids.includes(d.id))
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
              <span class="text-xs text-content-muted flex-shrink-0">{laneEvents.length}</span>
            </summary>
          {#if laneEvents.length === 0}
            <div class="px-8 py-1.5 text-xs text-content-muted">Sin eventos</div>
          {:else}
            {#each laneEvents as event, idx}
              <div
                role="button"
                tabindex="0"
                onclick={() => handleEventClick(event)}
                onkeydown={(e) => { if (e.key === 'Enter') handleEventClick(event) }}
                class={`flex items-center gap-1.5 px-8 py-1 hover:bg-surface-raised cursor-pointer border-b border-border-light last:border-b-0${$selectedEventIds.has(event.id) ? ' bg-surface-raised' : ''}${$activeEventId === event.id ? ' ring-1 ring-inset ring-primary-dark bg-primary-dark/10' : ''}`}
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
                {#if getDetalleDefsForEvent(event.code).length > 0}
                  {@const stDefs = getDetalleDefsForEvent(event.code)}
                  <div class="relative flex-shrink-0">
                    <button
                      onclick={(e) => { e.stopPropagation(); detalleOpenEventId = detalleOpenEventId === event.id ? null : event.id }}
                      class="text-[9px] px-1 rounded bg-surface-raised hover:bg-surface-hover text-content-secondary whitespace-nowrap leading-tight"
                    >{Object.keys(getDetalleValues(event)).length > 0 ? 'S' : '+'}</button>
                    {#if detalleOpenEventId === event.id}
                      <div class="absolute right-0 top-full mt-0.5 bg-surface-raised rounded shadow-lg border border-border z-50 py-1 min-w-[120px]">
                        {#each stDefs as sd (sd.id)}
                          {@const opts = (() => { try { return JSON.parse(sd.options) as string[] } catch { return [] } })()}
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
              </div>
            {/each}
          {/if}
          </details>
        {/if}
      {/each}
    {/if}
  </div>
</div>
