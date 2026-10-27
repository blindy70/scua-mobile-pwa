<script lang="ts">
  import { onMount, onDestroy } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import FloatingBotonera from './FloatingBotonera.svelte'
  import VisualButtonEditor from './VisualButtonEditor.svelte'
  import { startWindowMonitor, listenForAppQuit, emitReady, setupSyncInitListener, setupAnalysisWindowGroup } from '../stores/windowMonitor'
  import { selectedBotoneraId, currentBotoneraButtons } from '../stores/botoneraStore'
  import type { Botonera, DetalleDef, TagButton } from '../types'

  const LS_OPACITY = 'scua:botonera-opacity'

  let cleanups: (() => void)[] = []
  let editMode = $state(false)
  let editButtons = $state<TagButton[]>([])
  let editDetalleDefs = $state<DetalleDef[]>([])
  let editBotoneraId = $state('')
  let loadError = $state('')
  let opacityLevel = $state(100)
  let showOpacitySlider = $state(false)
  let opacityPopoverEl = $state<HTMLDivElement | null>(null)

  function loadOpacity() {
    try {
      const v = parseInt(localStorage.getItem(LS_OPACITY) ?? '100', 10)
      opacityLevel = isNaN(v) ? 100 : Math.min(100, Math.max(10, v))
    } catch { opacityLevel = 100 }
  }

  function setOpacity(v: number) {
    opacityLevel = Math.min(100, Math.max(10, v))
    try { localStorage.setItem(LS_OPACITY, String(opacityLevel)) } catch {}
  }

  function onStorageOpacity(e: StorageEvent) {
    if (e.key === LS_OPACITY && e.newValue != null) {
      const v = parseInt(e.newValue, 10)
      if (!isNaN(v)) opacityLevel = Math.min(100, Math.max(10, v))
    }
  }

  function onClickOutsideOpacity(e: MouseEvent) {
    if (opacityPopoverEl && !opacityPopoverEl.contains(e.target as Node)) {
      showOpacitySlider = false
    }
  }

  async function startEdit() {
    loadError = ''
    let id = $selectedBotoneraId
    if (!id) {
      try {
        const bList = await invoke<Botonera[]>('get_botoneras')
        if (bList.length === 0) {
          loadError = 'No hay botoneras. Créala desde el gestor de botoneras.'
          return
        }
        id = bList[0].id
      } catch {
        loadError = 'No se pudieron cargar las botoneras.'
        return
      }
    }
    try {
      const [btns, defs] = await Promise.all([
        invoke<TagButton[]>('get_buttons', { botoneraId: id }),
        invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: id }),
      ])
      selectedBotoneraId.set(id)
      currentBotoneraButtons.set(btns)
      editButtons = btns
      editDetalleDefs = defs
      editBotoneraId = id
      editMode = true
    } catch {
      loadError = 'No se pudo cargar la botonera activa.'
    }
  }

  function cancelEdit() {
    editMode = false
    editButtons = []
    editDetalleDefs = []
    editBotoneraId = ''
    loadError = ''
  }

  async function saveEdit(newButtons: TagButton[]) {
    if (!editBotoneraId) throw new Error('Sin botonera seleccionada')
    await invoke('save_buttons', { botoneraId: editBotoneraId, buttons: newButtons })
    currentBotoneraButtons.set(newButtons)
    editMode = false
    editButtons = []
    editDetalleDefs = []
    editBotoneraId = ''
  }

  onMount(() => {
    loadOpacity()
    window.addEventListener('storage', onStorageOpacity)
    window.addEventListener('mousedown', onClickOutsideOpacity)
    emitReady()
    cleanups.push(startWindowMonitor('botonera'))
    cleanups.push(listenForAppQuit())
    cleanups.push(setupSyncInitListener())
    cleanups.push(setupAnalysisWindowGroup('botonera'))
  })

  onDestroy(() => {
    window.removeEventListener('storage', onStorageOpacity)
    window.removeEventListener('mousedown', onClickOutsideOpacity)
    for (const fn of cleanups) fn()
  })
</script>

{#if editMode}
  <div class="w-screen h-screen bg-surface overflow-hidden flex flex-col">
    <div class="flex items-center gap-2 px-3 py-1.5 border-b border-border flex-shrink-0">
      <span class="text-sm font-semibold text-content uppercase tracking-wide">Modificar botonera</span>
    </div>
    <div class="flex-1 min-h-0">
      <VisualButtonEditor
        buttons={editButtons}
        detalleDefs={editDetalleDefs}
        onsave={saveEdit}
        oncancel={cancelEdit}
      />
    </div>
  </div>
{:else}
  <div class="w-screen h-screen bg-surface flex flex-col overflow-hidden" style="opacity: {opacityLevel / 100}">
    <header class="flex items-center gap-2 px-3 py-1.5 border-b border-border flex-shrink-0 bg-surface-alt">
      <span class="text-sm font-semibold text-content uppercase tracking-wide">Botonera</span>
      {#if loadError}
        <span class="text-xs text-red-400 truncate">{loadError}</span>
      {/if}
      <div class="relative" bind:this={opacityPopoverEl}>
        <button
          type="button"
          onclick={() => { showOpacitySlider = !showOpacitySlider }}
          class="flex items-center gap-1 px-1.5 py-1 rounded transition-colors text-content-secondary hover:text-content hover:bg-surface-raised"
          title="Transparencia"
        >
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <circle cx="12" cy="12" r="9" />
            <path d="M12 3v18" />
            <path d="M12 3a9 9 0 0 1 0 18" fill="currentColor" opacity="0.3" />
          </svg>
          <span class="text-[10px] leading-none">{opacityLevel}%</span>
        </button>
        {#if showOpacitySlider}
          <div class="absolute top-full left-0 mt-1 bg-surface-raised border border-border rounded-lg shadow-lg p-2.5 z-50 w-36">
            <label for="opacity-slider" class="text-[10px] text-content-muted uppercase tracking-wide block mb-1">Transparencia</label>
            <input
              id="opacity-slider"
              type="range"
              min="10"
              max="100"
              step="5"
              value={opacityLevel}
              oninput={(e) => setOpacity(parseInt((e.target as HTMLInputElement).value, 10))}
              class="w-full h-1.5 accent-blue-500 cursor-pointer"
            />
            <div class="flex justify-between text-[9px] text-content-muted mt-0.5">
              <span>10%</span>
              <span>100%</span>
            </div>
          </div>
        {/if}
      </div>
      <div class="ml-auto">
        <button
          type="button"
          onclick={startEdit}
          class="flex items-center gap-1.5 px-2.5 py-1 bg-surface-raised hover:bg-surface-hover text-content-secondary text-xs rounded-lg transition-colors"
          title="Modificar la botonera activa"
        >
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M15.232 5.232l3.536 3.536m-2.036-5.036a2.5 2.5 0 113.536 3.536L6.5 21.036H3v-3.572L16.732 3.732z"/></svg>
          Modificar
        </button>
      </div>
    </header>
    <div class="flex-1 min-h-0">
      <FloatingBotonera />
    </div>
  </div>
{/if}
