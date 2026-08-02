<script lang="ts">
  import { onMount, onDestroy } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import ExportManager from './ExportManager.svelte'
  import { selectedBotoneraId, currentBotoneraButtons } from '../stores/botoneraStore'
  import { listenForAppQuit, emitReady, setupSyncInitListener } from '../stores/windowMonitor'
  import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
  import type { DetalleDef } from '../types'

  let detalleDefs = $state<DetalleDef[]>([])

  let cleanups: (() => void)[] = []

  let botoneraCodes = $derived($currentBotoneraButtons.map(b => ({
    code: b.code,
    accion: b.accion ?? '',
  })))

  $effect(() => {
    const id = $selectedBotoneraId
    if (id) {
      invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: id }).then(defs => { detalleDefs = defs }).catch(() => { detalleDefs = [] })
    }
  })

  function closeWin() {
    getCurrentWebviewWindow().close()
  }

  onMount(() => {
    emitReady()
    cleanups.push(listenForAppQuit())
    cleanups.push(setupSyncInitListener())
  })

  onDestroy(() => {
    for (const fn of cleanups) fn()
  })
</script>

<div class="h-screen w-screen bg-surface text-content overflow-auto">
  <ExportManager show={true} onclose={closeWin} botoneraCodes={botoneraCodes} {detalleDefs} />
</div>
