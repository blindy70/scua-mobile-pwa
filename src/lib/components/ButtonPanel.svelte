<script lang="ts">
  import { onMount, untrack } from 'svelte'
  import { get } from 'svelte/store'
  import { invoke } from '@tauri-apps/api/core'
  import { emit, listen } from '@tauri-apps/api/event'
  import { WebviewWindow } from '@tauri-apps/api/webviewWindow'
  import { confirm } from '@tauri-apps/plugin-dialog'
  import type { TagButton, TagEvent, Botonera, Project, DetalleDef } from '../types'
  import { videoPath, isPlaying } from '../stores/videoStore'
  import { getMediaTime } from '../stores/mediaClock'
  import { addEvent } from '../stores/eventStore'
  import { currentProject } from '../stores/projectStore'
  import { selectedBotoneraId, botoneras, currentBotoneraButtons } from '../stores/botoneraStore'
  import { floatingBotoneraOpen } from '../stores/floatingStore'
  import { saveEvent, saveProject } from '../stores/persistence'
  import { hasFullAccess } from '../stores/licenseStore'
  import { computeZoneGrid, parseZoneNames } from '../utils/detalleZones'
  import VisualButtonEditor from './VisualButtonEditor.svelte'
  import ZonedButton from './ZonedButton.svelte'

  const CELL = 80

  let buttons = $state<TagButton[]>([])
  const LS_EDITOR = 'scua:editorOpen'
  const LS_FLOATING = 'scua:floatingOpen'
  const LS_BOTONERA = 'scua:editorBotoneraId'
  let showConfig = $state(false)
  // Use setShowConfig() instead of directly assigning showConfig to log every change
  function setShowConfig(v: boolean) {
    if (showConfig === v) return
    if (import.meta.env.DEV) console.log(`[SCUA] showConfig: ${showConfig} → ${v}`, new Error().stack?.split('\n').slice(2, 6).join(' | '))
    showConfig = v
    // Persist immediately so the keepalive interval can restore if needed
    try {
      if (v) {
        localStorage.setItem(LS_EDITOR, '1')
        localStorage.setItem(LS_BOTONERA, $selectedBotoneraId ?? '')
      } else {
        localStorage.removeItem(LS_EDITOR)
        localStorage.removeItem(LS_BOTONERA)
      }
    } catch {}
  }
  let activeRecordings = $state<Map<string, number>>(new Map())
  let pendingManualDetalles = $state<Map<string, Record<string, string>>>(new Map())
  let manualOrigin = $state<Map<string, { action: string; detallesJson?: string }>>(new Map())
  let detalleDefs = $state<DetalleDef[]>([])
  let bList = $state<Botonera[]>([])
  let containerEl = $state<HTMLDivElement | null>(null)
  let contentW = $state(640)
  let contentH = $state(400)
  let canvasW = $state(640)
  let canvasH = $state(400)
  let manualW = $state<number | null>(null)
  let manualH = $state<number | null>(null)
  let resizeDrag: { axis: 'w' | 'h'; start: number; startVal: number } | null = null
  let floatingWindow: WebviewWindow | null = null
  let floatingOpen = $state(false)
  let unlistenFloatingClick: (() => void) | null = null
  let unlistenFloatingClose: (() => void) | null = null
  let unlisteners: Array<() => void> = []

  let scaleX = $derived(contentW > 0 ? canvasW / contentW : 1)
  let scaleY = $derived(contentH > 0 ? canvasH / contentH : 1)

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

  function autoFitDims(availW: number, availH: number) {
    const aW = Math.max(availW - 16, 50)
    const aH = Math.max(availH - 16, 50)
    const s = Math.min(aW / contentW, aH / contentH)
    return { w: contentW * s, h: contentH * s }
  }

  function applyCanvas() {
    const el = untrack(() => containerEl)
    if (!el) return
    const padW = 16, padH = 8
    const availW = Math.max(el.clientWidth - padW, 50)
    const availH = Math.max(el.clientHeight - padH, 50)
    const auto = autoFitDims(el.clientWidth, el.clientHeight)
    canvasW = manualW !== null ? Math.min(manualW, availW) : auto.w
    canvasH = manualH !== null ? Math.min(manualH, availH) : auto.h
  }

  // Push state to floating window when it exists
  $effect(() => {
    if (!floatingOpen) return
    const rec = JSON.stringify([...activeRecordings])
    const btn = JSON.stringify(buttons)
    rec; btn
    untrack(() => {
      emit('botonera:recording', { activeRecordings: Object.fromEntries(activeRecordings) })
      emit('botonera:buttons', { buttons })
    })
  })

  // Recalculate content dimensions when buttons change
  $effect(() => {
    JSON.stringify(buttons)
    computeContentDims()
    applyCanvas()
  })

  // Handle container resizing (ResizeObserver)
  $effect(() => {
    if (!containerEl) return
    const ro = new ResizeObserver(() => {
      computeContentDims()
      applyCanvas()
    })
    ro.observe(containerEl)
    applyCanvas()
    return () => ro.disconnect()
  })

  function startResize(e: PointerEvent, axis: 'w' | 'h') {
    e.preventDefault()
    if (axis === 'w') {
      manualW = canvasW
      resizeDrag = { axis, start: e.clientX, startVal: canvasW }
    } else {
      manualH = canvasH
      resizeDrag = { axis, start: e.clientY, startVal: canvasH }
    }
  }

  async function openFloatingWindow() {
    unlistenFloatingClose?.()
    if (floatingWindow) {
      try { floatingWindow.show(); floatingWindow.setFocus() } catch (e) { console.error('Floating window focus error:', e) }
      return
    }
    try {
      const win = new WebviewWindow('botonera-flotante', {
        title: 'Botonera',
        width: 1000,
        height: 700,
        decorations: true,
        resizable: true,
        transparent: true,
      })
      win.once('tauri://created', () => {
        floatingWindow = win
        floatingOpen = true
        floatingBotoneraOpen.set(true)
        saveState()
      })
      win.once('tauri://error', (e) => {
        console.error('Floating window create error:', e)
        floatingWindow = null
        floatingOpen = false
        floatingBotoneraOpen.set(false)
        saveState()
      })
      listen('botonera:closed', () => {
        floatingWindow = null
        floatingOpen = false
        floatingBotoneraOpen.set(false)
        saveState()
      }).then(u => { unlistenFloatingClose = u })
    } catch (e) {
      console.error('Failed to create floating window:', e)
    }
  }

  onMount(async () => {
    await loadBotoneras()
    unlistenFloatingClick = await listen<{ button: TagButton; detalle_values?: Record<string, string>; time?: number }>('botonera:click', (ev) => {
      handleTag(ev.payload.button, ev.payload.detalle_values, false, undefined, ev.payload.time)
    })
    const unlistenReady = await listen('botonera:ready', () => {
      emit('botonera:init', {
        buttons,
        activeRecordings: Object.fromEntries(activeRecordings),
      })
    })
    unlisteners.push(unlistenReady)
    // Auto-recover floating window if state says it was open (page reloaded)
    try {
      if (localStorage.getItem('scua:floatingOpen') && !floatingWindow) {
        openFloatingWindow()
      }
    } catch {}

    // Backup: poll every 3s to detect if floating window was destroyed without event
    const pollInterval = setInterval(async () => {
      if (!floatingOpen) return
      try {
        const exists = await WebviewWindow.getByLabel('botonera-flotante')
        if (!exists) {
          floatingWindow = null
          floatingOpen = false
          floatingBotoneraOpen.set(false)
          saveState()
        }
      } catch {}
    }, 3000)
    unlisteners.push(() => clearInterval(pollInterval))
  })

  async function loadBotoneras() {
    try {
      const list = await invoke<Botonera[]>('get_botoneras')
      bList = list
      botoneras.set(list)
      const sel = $selectedBotoneraId
      if (sel) {
        await loadButtons(sel)
      } else if (list.length > 0) {
        selectedBotoneraId.set(list[0].id)
        await loadButtons(list[0].id)
      }
    } catch (e) {
      console.error('Failed to load botoneras:', e)
    }
  }

  async function loadButtons(botonera_id: string) {
    try {
      const saved = await invoke<TagButton[]>('get_buttons', { botoneraId: botonera_id })
      buttons = saved
      currentBotoneraButtons.set(saved)
      invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: botonera_id }).then(defs => { detalleDefs = defs }).catch(() => { detalleDefs = [] })
    } catch {
      buttons = []
      currentBotoneraButtons.set([])
      detalleDefs = []
    }
  }

  async function selectBotonera(id: string) {
    if (id === $selectedBotoneraId) return
    if (!(await confirm(`¿Cambiar a otra botonera? Los eventos existentes que no tengan un código en la nueva botonera dejarán de verse en la lista y timeline.`))) return
    selectedBotoneraId.set(id)
    await loadButtons(id)
    const proj = $currentProject
    if (proj) {
      const updated: Project = { ...proj, botonera_id: id }
      currentProject.set(updated)
      saveProject(updated)
    }
  }

  async function handleTag(btn: TagButton, detalleValues?: Record<string, string>, fromLink?: boolean, origin?: { action: string; detalles?: Record<string, string> }, atTime?: number) {
    const proj = $currentProject
    if (!proj || !$videoPath) return
    if (!get(hasFullAccess)) return

    // Un clic (y todos sus botones enlazados) comparte un único instante:
    // el capturado en la ventana de origen al producirse la pulsación.
    const tagTime = atTime ?? getMediaTime()

    if (btn.mode === 'manual') {
      const existing = activeRecordings.get(btn.code)
      if (existing !== undefined) {
        const end = tagTime
        const pending = pendingManualDetalles.get(btn.code)
        const recOrigin = manualOrigin.get(btn.code)
        const endOrigin = fromLink ? origin : undefined
        const startAdj = Math.max(0, existing - btn.pre_seconds)
        const event: TagEvent = {
          id: crypto.randomUUID(),
          project_id: proj.id,
          code: btn.code,
          label: btn.label || btn.code,
          color: btn.color,
          mode: btn.mode,
          start_time: startAdj,
          end_time: Math.max(startAdj + 0.5, end + btn.post_seconds),
          created_at: new Date().toISOString(),
          detalle_values: pending ? JSON.stringify(pending) : undefined,
          start_action: recOrigin?.action ?? 'manual',
          start_detalles: recOrigin?.detallesJson,
          end_action: endOrigin?.action ?? 'manual',
          end_detalles: endOrigin?.detalles ? JSON.stringify(endOrigin.detalles) : undefined,
        }
        activeRecordings.delete(btn.code)
        activeRecordings = new Map(activeRecordings)
        pendingManualDetalles.delete(btn.code)
        pendingManualDetalles = new Map(pendingManualDetalles)
        manualOrigin.delete(btn.code)
        manualOrigin = new Map(manualOrigin)
        addEvent(event)
        saveEvent(event)
      } else {
        activeRecordings.set(btn.code, tagTime)
        activeRecordings = new Map(activeRecordings)
        if (detalleValues) {
          pendingManualDetalles.set(btn.code, detalleValues)
          pendingManualDetalles = new Map(pendingManualDetalles)
        }
        const startOrigin = fromLink ? origin : undefined
        manualOrigin.set(btn.code, { action: startOrigin?.action ?? 'manual', detallesJson: startOrigin?.detalles ? JSON.stringify(startOrigin.detalles) : undefined })
        manualOrigin = new Map(manualOrigin)
      }
      if (!fromLink) triggerLinks(btn, detalleValues, tagTime)
      if (!get(isPlaying)) isPlaying.set(true)
      return
    }

    if (btn.mode === 'etiqueta') {
      const t = tagTime
      const event: TagEvent = {
        id: crypto.randomUUID(),
        project_id: proj.id,
        code: btn.code,
        label: btn.label || btn.code,
        color: btn.color,
        mode: btn.mode,
        start_time: t,
        end_time: t + 0.5,
        created_at: new Date().toISOString(),
        detalle_values: detalleValues ? JSON.stringify(detalleValues) : undefined,
      }
      addEvent(event)
      saveEvent(event)
      if (!fromLink) triggerLinks(btn, detalleValues, tagTime)
      if (!get(isPlaying)) isPlaying.set(true)
      return
    }

    const now = tagTime
    const start = Math.max(0, now - btn.pre_seconds)
    const end = Math.max(start + 0.5, now + btn.post_seconds)

    const event: TagEvent = {
      id: crypto.randomUUID(),
      project_id: proj.id,
      code: btn.code,
      label: btn.label || btn.code,
      color: btn.color,
      mode: btn.mode,
      start_time: start,
      end_time: end,
      created_at: new Date().toISOString(),
      detalle_values: detalleValues ? JSON.stringify(detalleValues) : undefined,
    }

    addEvent(event)
    saveEvent(event)
    if (!fromLink) triggerLinks(btn, detalleValues, tagTime)
    if (!get(isPlaying)) isPlaying.set(true)
  }

  function triggerLinks(btn: TagButton, detalleValues?: Record<string, string>, tagTime: number = getMediaTime()) {
    let linkIds: string[]
    try { linkIds = JSON.parse(btn.links) } catch { return }
    const origin = { action: btn.accion ?? '', detalles: detalleValues }
    for (const id of linkIds) {
      const target = buttons.find(b => b.id === id)
      // Se reutiliza el instante de la pulsación original para que el evento
      // enlazado no se registre más tarde por el recorrido entre ventanas.
      if (target) handleTag(target, undefined, true, origin, tagTime)
    }
  }

  function isRecording(btn: TagButton): boolean {
    return activeRecordings.has(btn.code)
  }

  function handleKeydown(e: KeyboardEvent) {
    // Prevent browser shortcuts that could reload/reset the page
    if ((e.ctrlKey || e.metaKey) && ['s', 'r', 'w'].includes(e.key.toLowerCase())) {
      e.preventDefault()
      return
    }
    if (e.key === 'F5') {
      e.preventDefault()
      return
    }
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return
    // La barra espaciadora queda reservada para pausar/reanudar el vídeo (la gestiona VideoPlayer)
    if (e.code === 'Space') {
      e.preventDefault()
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

  function saveState() {
    try {
      if (floatingOpen) localStorage.setItem(LS_FLOATING, '1')
      else localStorage.removeItem(LS_FLOATING)
    } catch {}
  }

  function restoreState() {
    try {
      const saved = localStorage.getItem(LS_EDITOR)
      if (import.meta.env.DEV) console.log('[SCUA] restoreState: LS_EDITOR =', saved, 'showConfig =', showConfig)
      if (saved) {
        setShowConfig(true)
        const savedId = localStorage.getItem(LS_BOTONERA)
        if (savedId && savedId !== $selectedBotoneraId) {
          selectBotonera(savedId)
        }
      }
    } catch {}
  }

  onMount(() => {
    if (import.meta.env.DEV) console.log('[SCUA] ButtonPanel mounted')
    const handler = (e: KeyboardEvent) => handleKeydown(e)
    window.addEventListener('keydown', handler)

    // Restore editor state after page reload/discard
    restoreState()

    // Save when page is hidden (tab switch, window minimize)
    const onVis = () => {
      if (document.hidden) saveState()
    }
    document.addEventListener('visibilitychange', onVis)

    // Save when page is about to unload; also close floating window
    const onUnload = () => {
      saveState()
      if (floatingWindow) {
        emit('botonera:close-floating', {})
      }
    }
    window.addEventListener('beforeunload', onUnload)

    // Keepalive: every 500ms, if localStorage says editor should be open but showConfig
    // is false (e.g. due to spurious key event or WebView2 page discard), reopen it
    const keepAlive = setInterval(() => {
      try {
        if (localStorage.getItem(LS_EDITOR) && !showConfig) {
          if (import.meta.env.DEV) console.warn('[SCUA] Editor cerrado inesperadamente, restaurando desde localStorage')
          setShowConfig(true)
        }
      } catch {}
    }, 500)

    return () => {
      if (import.meta.env.DEV) console.log('[SCUA] ButtonPanel unmounting')
      clearInterval(keepAlive)
      window.removeEventListener('keydown', handler)
      document.removeEventListener('visibilitychange', onVis)
      window.removeEventListener('beforeunload', onUnload)
      unlistenFloatingClick?.()
      unlistenFloatingClose?.()
      for (const u of unlisteners) u()
    }
  })

  async function handleSaveConfig(newButtons: TagButton[]): Promise<void> {
    const id = $selectedBotoneraId
    if (!id) return
    await invoke('save_buttons', { botoneraId: id, buttons: newButtons })
    buttons = newButtons
    currentBotoneraButtons.set(newButtons)
    setShowConfig(false)
  }
</script>

<div class="h-full flex flex-col">
  <div class="flex items-center justify-between px-3 py-2 border-b border-border">
    <div class="flex items-center gap-2">
      <h3 class="text-sm font-semibold text-content uppercase tracking-wide">Botonera</h3>
      {#if bList.length > 0}
        <select
          value={$selectedBotoneraId}
          onchange={(e) => selectBotonera((e.target as HTMLSelectElement).value)}
          class="bg-surface-raised text-content text-xs rounded px-1.5 py-0.5 border border-border"
        >
          {#each bList as b (b.id)}
            <option value={b.id}>{b.name}</option>
          {/each}
        </select>
      {/if}
    </div>
    <div class="flex items-center gap-2">
      <button
        type="button"
        onclick={openFloatingWindow}
        class="text-xs text-accent hover:text-accent-hover transition-colors"
      >
        Ventana flotante
      </button>
      <button
        type="button"
        onclick={() => setShowConfig(true)}
        class="text-xs text-primary hover:text-primary-hover transition-colors"
      >
        Configurar
      </button>
    </div>
  </div>

  <div class="flex-1 overflow-hidden" bind:this={containerEl}>
    {#if buttons.length === 0}
      <div class="flex items-center justify-center h-full text-xs text-content-muted">Sin botones. Configura desde el botón "Configurar" o en Gestión de Botoneras.</div>
    {:else}
      <div class="w-full h-full flex items-center justify-center p-2 pb-0">
        <div
          class="relative border border-border rounded-xl overflow-hidden bg-surface flex-shrink-0 flex"
          style="width:{canvasW}px;height:{canvasH}px"
        >
          <div class="flex-1 relative min-h-0">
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
          <div
            class="w-3 bg-surface-raised hover:bg-primary-dark/60 cursor-col-resize flex-shrink-0 transition-colors active:bg-primary-dark/70 flex flex-col items-center justify-center gap-1 border-l border-border user-select-none"
            onpointerdown={(e) => startResize(e, 'w')}
            role="separator"
            aria-label="Arrastrar para redimensionar el ancho"
          >
            <span class="h-3 w-0.5 rounded-full bg-content-muted"></span>
            <span class="h-3 w-0.5 rounded-full bg-content-muted"></span>
            <span class="h-3 w-0.5 rounded-full bg-content-muted"></span>
          </div>
          <div class="absolute bottom-0 left-0 right-0 flex flex-col">
            <div
              class="h-3 bg-surface-raised hover:bg-primary-dark/60 cursor-row-resize flex-shrink-0 transition-colors active:bg-primary-dark/70 flex items-center justify-center gap-1 border-t border-border user-select-none"
              onpointerdown={(e) => startResize(e, 'h')}
              role="separator"
              aria-label="Arrastrar para redimensionar el alto"
            >
              <span class="w-6 h-0.5 rounded-full bg-content-muted"></span>
              <span class="w-6 h-0.5 rounded-full bg-content-muted"></span>
              <span class="w-6 h-0.5 rounded-full bg-content-muted"></span>
            </div>
          </div>
        </div>
      </div>
    {/if}
  </div>
</div>

<svelte:window
  onpointermove={(e) => { if (resizeDrag) { const el = containerEl; if (!el) return; const pad = 16; const avail = (resizeDrag.axis === 'w' ? el.clientWidth : el.clientHeight) - pad; if (avail < 50) return; const delta = resizeDrag.axis === 'w' ? e.clientX - resizeDrag.start : e.clientY - resizeDrag.start; const v = Math.max(50, Math.min(resizeDrag.startVal + delta, avail)); if (resizeDrag.axis === 'w') { manualW = v; canvasW = v } else { manualH = v; canvasH = v } } }}
  onpointerup={() => { if (resizeDrag) { resizeDrag = null } }}
/>

{#if showConfig}
  <VisualButtonEditor
    buttons={buttons}
    detalleDefs={detalleDefs}
    onsave={handleSaveConfig}
    oncancel={() => setShowConfig(false)}
  />
{/if}
