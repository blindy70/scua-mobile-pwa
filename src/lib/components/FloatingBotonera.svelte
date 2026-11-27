<script lang="ts">
  import { onMount, onDestroy } from 'svelte'
  import { listen, emit } from '@tauri-apps/api/event'
  import { invoke } from '@tauri-apps/api/core'
  import type { TagButton, DetalleDef } from '../types'
  import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
  import { selectedBotoneraId, currentBotoneraButtons } from '../stores/botoneraStore'
  import { isPlaying } from '../stores/videoStore'
  import { getMediaTime } from '../stores/mediaClock'
  import ZonedButton from './ZonedButton.svelte'
  import { computeZoneGrid, parseZoneNames } from '../utils/detalleZones'

  const CELL = 80
  const LS_OPACITY = 'scua:botonera-opacity'

  let buttons = $state<TagButton[]>([])
  let detalleDefs = $state<DetalleDef[]>([])
  let contentW = $state(640)
  let contentH = $state(400)
  let winW = $state(800)
  let winH = $state(600)
  let activeRecordings = $state<Map<string, number>>(new Map())
  let containerEl = $state<HTMLDivElement | null>(null)
  let opacityLevel = $state(100)
  let scaleX = $derived(contentW > 0 ? winW / contentW : 1)
  let scaleY = $derived(contentH > 0 ? winH / contentH : 1)

  function loadOpacity() {
    try {
      const v = parseInt(localStorage.getItem(LS_OPACITY) ?? '100', 10)
      opacityLevel = isNaN(v) ? 100 : Math.min(100, Math.max(10, v))
    } catch { opacityLevel = 100 }
  }

  function onStorageOpacity(e: StorageEvent) {
    if (e.key === LS_OPACITY && e.newValue != null) {
      const v = parseInt(e.newValue, 10)
      if (!isNaN(v)) opacityLevel = Math.min(100, Math.max(10, v))
    }
  }

  let unlisteners: Array<() => void> = []

  function computeContentDims() {
    let maxX = 0, maxY = 0
    for (const b of buttons) {
      const bw = (b.width ?? 1) * CELL
      const bh = (b.height ?? 1) * CELL
      const bx = (b.x ?? 0) * CELL
      const by = (b.y ?? 0) * CELL
      maxX = Math.max(maxX, bx + bw)
      maxY = Math.max(maxY, by + bh)
    }
    contentW = Math.max(maxX + 20, 200)
    contentH = Math.max(maxY + 20, 100)
  }

  async function closeWindow() {
    const win = getCurrentWebviewWindow()
    win.close()
  }

  // Prevent Ctrl-based shortcuts that could reload the page
  function preventShortcuts(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && ['s', 'r'].includes(e.key.toLowerCase())) {
      e.preventDefault()
    }
    if (e.key === 'F5') {
      e.preventDefault()
    }
    if (e.code === 'Space') {
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return
      e.preventDefault()
      isPlaying.update(v => !v)
    }
  }
  window.addEventListener('keydown', preventShortcuts)
  onDestroy(() => { window.removeEventListener('keydown', preventShortcuts) })

  onMount(async () => {
    loadOpacity()
    window.addEventListener('storage', onStorageOpacity)
    const keyHandler = (e: KeyboardEvent) => handleKeydown(e)
    window.addEventListener('keydown', keyHandler)

    const u1 = await listen<{
      buttons: TagButton[]
      activeRecordings: Record<string, number>
    }>('botonera:init', (ev) => {
      buttons = ev.payload.buttons
      activeRecordings = new Map(Object.entries(ev.payload.activeRecordings))
    })
    unlisteners.push(u1)

    const u2 = await listen<{
      activeRecordings: Record<string, number>
    }>('botonera:recording', (ev) => {
      activeRecordings = new Map(Object.entries(ev.payload.activeRecordings))
    })
    unlisteners.push(u2)

    const u3 = await listen<{
      buttons: TagButton[]
    }>('botonera:buttons', (ev) => {
      buttons = ev.payload.buttons
    })
    unlisteners.push(u3)

    await emit('botonera:ready')

    // Close when main window requests it
    const uCloseFloating = await listen('botonera:close-floating', () => {
      closeWindow()
    })
    unlisteners.push(uCloseFloating)
    unlisteners.push(() => window.removeEventListener('keydown', keyHandler))
  })

  onDestroy(() => {
    window.removeEventListener('storage', onStorageOpacity)
    for (const u of unlisteners) u()
  })

  $effect(() => {
    JSON.stringify(buttons)
    computeContentDims()
  })

  $effect(() => {
    const btns = $currentBotoneraButtons
    if (btns.length > 0) {
      buttons = btns
    }
  })

  $effect(() => {
    const id = $selectedBotoneraId
    if (id) {
      invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: id }).then(defs => { detalleDefs = defs }).catch(() => { detalleDefs = [] })
    }
  })

  $effect(() => {
    if (!containerEl) return
    const ro = new ResizeObserver(([entry]) => {
      const cr = entry.contentRect
      winW = cr.width
      winH = cr.height
    })
    ro.observe(containerEl)
    winW = containerEl.clientWidth
    winH = containerEl.clientHeight
    return () => ro.disconnect()
  })

  function isRecording(btn: TagButton): boolean {
    return activeRecordings.has(btn.code)
  }

  async function handleTag(btn: TagButton, detalleValues?: Record<string, string>) {
    // Se captura aquí, en el instante de la pulsación (ratón o atajo), y se
    // reutiliza en la ventana que crea el evento, incluidos los botones enlazados.
    const time = getMediaTime()
    await emit('botonera:click', { button: btn, detalle_values: detalleValues, time })
  }

  function handleKeydown(e: KeyboardEvent) {
    // Prevent browser shortcuts that could reload/reset the page
    if ((e.ctrlKey || e.metaKey) && ['s', 'r'].includes(e.key.toLowerCase())) {
      e.preventDefault()
    }
    if (e.key === 'F5') {
      e.preventDefault()
    }
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return
    // La barra espaciadora queda reservada para pausar/reanudar el vídeo
    if (e.code === 'Space') {
      e.preventDefault()
      isPlaying.update(v => !v)
      return
    }
    const btn = buttons.find(b => b.atajo === e.key)
    if (btn) {
      e.preventDefault()
      handleTag(btn)
      return
    }
    for (const b of buttons) {
      const grid = computeZoneGrid(b, detalleDefs)
      if (!grid) continue
      const atajos = parseZoneNames(b.detalle_atajos)
      const cell = grid.cells.find(c => atajos[c.key] === e.key)
      if (cell) {
        e.preventDefault()
        handleTag(b, cell.values)
        return
      }
    }
  }
</script>

<div class="w-full h-full bg-surface overflow-hidden relative" style="opacity: {opacityLevel / 100}" bind:this={containerEl}>
  {#if buttons.length === 0}
    <div class="flex items-center justify-center h-full text-sm text-content-muted">
      Sin botones
    </div>
  {:else}
    <div class="relative w-full h-full">
      {#each buttons as btn (btn.id)}
        <ZonedButton
          {btn}
          {detalleDefs}
          x={(btn.x ?? 0) * CELL * scaleX}
          y={(btn.y ?? 0) * CELL * scaleY}
          w={(btn.width ?? 1) * CELL * scaleX}
          h={(btn.height ?? 1) * CELL * scaleY}
          recording={isRecording(btn)}
          onTag={handleTag}
        />
      {/each}
    </div>
  {/if}
</div>
