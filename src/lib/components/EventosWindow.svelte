<script lang="ts">
  import { onMount, onDestroy } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import EventListPanel from './EventListPanel.svelte'
  import { selectedBotoneraId, currentBotoneraButtons } from '../stores/botoneraStore'
  import { isPlaying } from '../stores/videoStore'
  import { startWindowMonitor, listenForAppQuit, emitReady, setupSyncInitListener, setupAnalysisWindowGroup } from '../stores/windowMonitor'
  import type { DetalleDef } from '../types'

  let detalleDefs = $state<DetalleDef[]>([])
  let prevBotId = ''

  let cleanups: (() => void)[] = []

  onMount(() => {
    emitReady()
    cleanups.push(startWindowMonitor('eventos'))
    cleanups.push(listenForAppQuit())
    cleanups.push(setupSyncInitListener())
    cleanups.push(setupAnalysisWindowGroup('eventos'))
    const onKey = (e: KeyboardEvent) => {
      if (e.code !== 'Space') return
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return
      e.preventDefault()
      isPlaying.update(v => !v)
    }
    window.addEventListener('keydown', onKey)
    cleanups.push(() => window.removeEventListener('keydown', onKey))
  })

  onDestroy(() => {
    for (const fn of cleanups) fn()
  })

  $effect(() => {
    const id = $selectedBotoneraId
    if (id && id !== prevBotId) {
      prevBotId = id
      invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: id }).then(defs => { detalleDefs = defs }).catch(() => { detalleDefs = [] })
    }
  })

  let codeFilters = $derived($currentBotoneraButtons.map(b => ({
    id: b.id,
    code: b.code,
    label: b.label || b.code,
    accion: b.accion ?? '',
    color: b.color,
    mode: b.mode,
    detalles: b.detalles ?? '[]',
  })))
</script>

<div class="h-screen w-screen bg-surface flex flex-col overflow-hidden">
  <EventListPanel
    botoneraCodes={codeFilters}
    {detalleDefs}
    panelWidth={320}
  />
</div>
