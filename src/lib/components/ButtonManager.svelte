<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { confirm, open, save } from '@tauri-apps/plugin-dialog'
  import { writeTextFile, readTextFile } from '@tauri-apps/plugin-fs'
  import type { Botonera, TagButton, DetalleDef } from '../types'
  import type { MobileBotoneraFile, MobileBotoneraButton } from '../utils/liveLog'
  import VisualButtonEditor from './VisualButtonEditor.svelte'
  import DetalleDefEditor from './DetalleDefEditor.svelte'
  import { botoneras } from '../stores/botoneraStore'
  import { hasFullAccess } from '../stores/licenseStore'
  import { get } from 'svelte/store'

  let { onBack }: { onBack: () => void } = $props()

  let bList = $state<Botonera[]>([])
  let loading = $state(true)
  let view = $state<'list' | 'edit-buttons' | 'edit-detalles'>('list')
  let editingBotonera = $state<Botonera | null>(null)
  let editingButtons = $state<TagButton[]>([])
  let showNewPrompt = $state(false)
  let newName = $state('')
  let renamingId = $state<string | null>(null)
  let renameVal = $state('')
  let editingDetalles = $state<Botonera | null>(null)
  let editingDetalleDefs = $state<DetalleDef[]>([])
  let currentDetalleDefs = $state<DetalleDef[]>([])

  const SS_VIEW = 'scua:btmgrView'
  const SS_BOT_ID = 'scua:btmgrBotId'

  function saveViewState() {
    try {
      sessionStorage.setItem(SS_VIEW, view)
      const id = editingBotonera?.id || editingDetalles?.id || ''
      if (id) sessionStorage.setItem(SS_BOT_ID, id)
      else sessionStorage.removeItem(SS_BOT_ID)
    } catch {}
  }

  function clearViewState() {
    try {
      sessionStorage.removeItem(SS_VIEW)
      sessionStorage.removeItem(SS_BOT_ID)
    } catch {}
  }

  onMount(async () => {
    await loadBotoneras()
    // Restore editing view after page discard (WebView2 backgrounding)
    try {
      const savedView = sessionStorage.getItem('scua:btmgrView')
      const savedId = sessionStorage.getItem('scua:btmgrBotId')
      if ((savedView === 'edit-buttons' || savedView === 'edit-detalles') && savedId) {
        const bot = bList.find(b => b.id === savedId)
        if (bot) {
          if (savedView === 'edit-buttons') await openEdit(bot)
          else await openDetalleEdit(bot)
        }
      }
    } catch {}
  })

  async function loadBotoneras() {
    loading = true
    try {
      bList = await invoke<Botonera[]>('get_botoneras')
      botoneras.set(bList)
    } catch (e) {
      console.error('Failed to load botoneras:', e)
    }
    loading = false
  }

  async function createBotonera() {
    if (!newName.trim()) return
    try {
      const bot = await invoke<Botonera>('create_botonera', { name: newName.trim() })
      editingBotonera = bot
      editingButtons = []
      newName = ''
      showNewPrompt = false
      await loadBotoneras()
    } catch (e) {
      console.error('Failed to create botonera:', e)
    }
  }

  async function deleteBot(bot: Botonera) {
    if (!(await confirm(`¿Eliminar botonera "${bot.name}" y todos sus botones?`))) return
    try {
      await invoke('delete_botonera', { botoneraId: bot.id })
      await loadBotoneras()
    } catch (e) {
      console.error('Failed to delete botonera:', e)
    }
  }

  function startRename(bot: Botonera) {
    renamingId = bot.id
    renameVal = bot.name
  }

  async function doRename(bot: Botonera) {
    if (!renameVal.trim()) return
    try {
      await invoke('rename_botonera', { botoneraId: bot.id, name: renameVal.trim() })
      renamingId = null
      await loadBotoneras()
    } catch (e) {
      console.error('Failed to rename botonera:', e)
    }
  }

  async function openEdit(bot: Botonera) {
    try {
      const [btns, defs] = await Promise.all([
        invoke<TagButton[]>('get_buttons', { botoneraId: bot.id }),
        invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: bot.id }),
      ])
      editingButtons = btns
      editingBotonera = bot
      currentDetalleDefs = defs
      view = 'edit-buttons'
      saveViewState()
    } catch (e) {
      console.error('Failed to load buttons:', e)
    }
  }

  async function openDetalleEdit(bot: Botonera) {
    try {
      const defs = await invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: bot.id })
      editingDetalleDefs = defs
      editingDetalles = bot
      view = 'edit-detalles'
      saveViewState()
    } catch (e) {
      console.error('Failed to load detalle defs:', e)
    }
  }

  async function handleSaveDetalleDefs(defs: DetalleDef[]): Promise<void> {
    if (!editingDetalles) return
    await invoke('save_detalle_defs', { botoneraId: editingDetalles.id, defs })
    editingDetalles = null
    editingDetalleDefs = []
    view = 'list'
    clearViewState()
  }

  function handleCancelDetalleDefs() {
    editingDetalles = null
    editingDetalleDefs = []
    view = 'list'
    clearViewState()
  }

  async function handleSave(btns: TagButton[]): Promise<void> {
    if (!editingBotonera) return
    await invoke('save_buttons', { botoneraId: editingBotonera.id, buttons: btns })
    editingBotonera = null
    editingButtons = []
    view = 'list'
    clearViewState()
  }

  function handleCancel() {
    editingBotonera = null
    editingButtons = []
    view = 'list'
    clearViewState()
  }

  async function exportBotonera(bot: Botonera) {
    if (!get(hasFullAccess)) return
    try {
      const [btns, defs] = await Promise.all([
        invoke<TagButton[]>('get_buttons', { botoneraId: bot.id }),
        invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: bot.id }),
      ])
      const data = JSON.stringify({ name: bot.name, buttons: btns, detalleDefs: defs }, null, 2)
      const path = await save({
        defaultPath: `${bot.name}.json`,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      })
      if (!path) return
      await writeTextFile(path, data)
    } catch (e) {
      console.error('Failed to export botonera:', e)
    }
  }

  async function exportMobileBotonera(bot: Botonera) {
    if (!get(hasFullAccess)) return
    try {
      const [btns, defs] = await Promise.all([
        invoke<TagButton[]>('get_buttons', { botoneraId: bot.id }),
        invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: bot.id }),
      ])
      const buttons: MobileBotoneraButton[] = btns
        .slice()
        .sort((a, b) => (a.sort_order ?? 0) - (b.sort_order ?? 0))
        .map(b => ({
          id: b.id,
          code: b.code,
          label: b.label,
          color: b.color,
          mode: b.mode,
          pre_seconds: b.pre_seconds || 0,
          post_seconds: b.post_seconds || 0,
          sort_order: b.sort_order,
          x: b.x,
          y: b.y,
          width: b.width,
          height: b.height,
          atajo: b.atajo,
          accion: b.accion,
          links: b.links,
          detalles: b.detalles,
          detalle_mode: b.detalle_mode,
          detalle_order: b.detalle_order,
          detalle_zone_names: b.detalle_zone_names,
          detalle_atajos: b.detalle_atajos,
        }))
      const detalle_defs = defs.map(d => ({
        id: d.id,
        botonera_id: d.botonera_id,
        name: d.name,
        options: d.options,
      }))
      const data: MobileBotoneraFile = {
        format: 'scua-mobile-botonera',
        version: 1,
        exported_at: new Date().toISOString(),
        botonera: { id: bot.id, name: bot.name },
        detalle_defs,
        buttons,
      }
      const path = await save({
        defaultPath: `scua-mobile-botonera-${bot.name.replace(/[^a-z0-9-_]/gi, '-')}.v1.json`,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      })
      if (!path) return
      await writeTextFile(path, JSON.stringify(data, null, 2))
    } catch (e) {
      console.error('Failed to export mobile botonera:', e)
    }
  }

  async function exportBotoneraCsv(bot: Botonera) {
    if (!get(hasFullAccess)) return
    try {
      const btns = await invoke<TagButton[]>('get_buttons', { botoneraId: bot.id })
      const header = 'code;label;accion;color;mode;pre_seconds;post_seconds;atajo;links;detalles;detalle_mode;detalle_order;detalle_zone_names;detalle_atajos'
      const rows = btns.map(b =>
        `${b.code};${b.label};${b.accion ?? ''};${b.color};${b.mode};${b.pre_seconds};${b.post_seconds};${b.atajo};"${b.links}";"${b.detalles}";${b.detalle_mode ?? 'none'};"${b.detalle_order ?? ''}";"${b.detalle_zone_names ?? '{}'}";"${b.detalle_atajos ?? '{}'}"`
      )
      const csv = [header, ...rows].join('\n')
      const path = await save({
        defaultPath: `${bot.name}.csv`,
        filters: [{ name: 'CSV', extensions: ['csv'] }],
      })
      if (!path) return
      await writeTextFile(path, csv)
    } catch (e) {
      console.error('Failed to export botonera CSV:', e)
    }
  }

  async function importBotonera() {
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      })
      if (!path) return
      const content = await readTextFile(path as string)
      const data = JSON.parse(content)
      if (!data.name || !Array.isArray(data.buttons)) {
        console.error('Invalid botonera file')
        return
      }
      const bot = await invoke<Botonera>('create_botonera', { name: data.name })
      await invoke('save_buttons', { botoneraId: bot.id, buttons: data.buttons })
      if (Array.isArray(data.detalleDefs)) {
        await invoke('save_detalle_defs', { botoneraId: bot.id, defs: data.detalleDefs })
      }
      await loadBotoneras()
    } catch (e) {
      console.error('Failed to import botonera:', e)
    }
  }

  function formatDate(iso: string): string {
    try {
      return new Date(iso).toLocaleDateString('es-ES', {
        year: 'numeric', month: 'short', day: 'numeric'
      })
    } catch {
      return iso
    }
  }
</script>

<div class="flex-1 w-full min-h-0 bg-surface text-content flex flex-col 
select-none">
  {#if view === 'list'}
    <header class="bg-surface-alt border-b border-border-light px-4 py-2 flex items-center justify-between flex-shrink-0">
      <div class="flex items-center gap-3">
        <button
          type="button"
          onclick={onBack}
          class="text-content-dim hover:text-content transition-colors"
          title="Volver al inicio"
        >
          <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M15 19l-7-7 7-7" />
          </svg>
        </button>
        <h1 class="text-lg font-bold tracking-tight">
          <span class="text-primary">SCUA</span>
          <span class="text-content-dim font-normal text-base ml-2">/ Botoneras</span>
        </h1>
      </div>
    </header>

    <div class="flex-1 overflow-auto p-6">
      {#if loading}
        <div class="flex items-center justify-center h-full text-content-muted">Cargando...</div>
      {:else}
        <div class="max-w-3xl mx-auto">
          <div class="flex items-center justify-between mb-4">
            <h2 class="text-sm font-semibold text-content-dim uppercase tracking-wider">
              {bList.length} botonera{bList.length !== 1 ? 's' : ''}
            </h2>
            <div class="flex items-center gap-2">
              <button
                type="button"
                onclick={importBotonera}
                class="px-3 py-1.5 bg-green-600 hover:bg-green-500 text-content-inverse text-sm rounded-lg transition-colors"
              >
                Importar
              </button>
              <button
                type="button"
                onclick={() => showNewPrompt = true}
                class="px-3 py-1.5 bg-primary hover:bg-primary-hover text-content-inverse text-sm rounded-lg transition-colors"
              >
                + Nueva
              </button>
            </div>
          </div>

          {#if showNewPrompt}
            <div class="bg-surface rounded-xl border border-border-light p-4 mb-4">
              <div class="flex items-center gap-2">
                <input
                  type="text"
                  bind:value={newName}
                  placeholder="Nombre de la botonera"
                  class="flex-1 bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm"
                  onkeydown={(e) => { if (e.key === 'Enter') createBotonera(); if (e.key === 'Escape') { showNewPrompt = false; newName = '' } }}
                />
                <button
                  type="button"
                  onclick={createBotonera}
                  disabled={!newName.trim()}
                  class="px-3 py-1.5 bg-green-600 hover:bg-green-500 disabled:bg-surface-raised disabled:text-content-dim text-content-inverse text-sm rounded-lg transition-colors"
                >
                  Crear
                </button>
                <button
                  type="button"
                  onclick={() => { showNewPrompt = false; newName = '' }}
                  class="px-3 py-1.5 bg-surface-raised hover:bg-surface-hover text-content text-sm rounded-lg transition-colors"
                >
                  Cancelar
                </button>
              </div>
            </div>
          {/if}

          {#if bList.length === 0}
            <div class="flex flex-col items-center justify-center h-48 text-content-muted">
              <p class="text-sm">No hay botoneras. Crea una nueva.</p>
            </div>
          {:else}
            <div class="space-y-2">
              {#each bList as bot (bot.id)}
                <div class="bg-surface rounded-xl border border-border-light p-4 flex items-center justify-between gap-4 hover:border-border-light transition-colors">
                  <div class="flex-1 min-w-0">
                    {#if renamingId === bot.id}
                      <div class="flex items-center gap-2">
                        <input
                          type="text"
                          bind:value={renameVal}
                          class="bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm flex-1"
                          onkeydown={(e) => { if (e.key === 'Enter') doRename(bot); if (e.key === 'Escape') renamingId = null }}
                        />
                        <button type="button" onclick={() => doRename(bot)} class="px-2 py-1.5 bg-primary hover:bg-primary-hover text-content-inverse text-xs rounded-lg">Guardar</button>
                        <button type="button" onclick={() => renamingId = null} class="px-2 py-1.5 bg-surface-raised hover:bg-surface-hover text-content text-xs rounded-lg">Cancelar</button>
                      </div>
                    {:else}
                      <p class="text-sm font-medium text-content">{bot.name}</p>
                      <p class="text-xs text-content-muted mt-0.5">{formatDate(bot.created_at)}</p>
                    {/if}
                  </div>
                  <div class="flex items-center gap-1.5 flex-shrink-0">
                    <button
                      type="button"
                      onclick={() => openEdit(bot)}
                      class="px-3 py-1.5 bg-primary-dark hover:bg-primary text-content-inverse text-xs rounded-lg transition-colors"
                    >
                      Editar botones
                    </button>
                    <button
                      type="button"
                      onclick={() => openDetalleEdit(bot)}
                      class="px-3 py-1.5 bg-purple-700 hover:bg-purple-600 text-content-inverse text-xs rounded-lg transition-colors"
                    >
                      Detalles
                    </button>
                    <button
                      type="button"
                      onclick={() => exportBotonera(bot)}
                      disabled={!$hasFullAccess}
                      class="px-3 py-1.5 bg-green-600 hover:bg-green-500 disabled:opacity-40 disabled:cursor-not-allowed text-content-inverse text-xs rounded-lg transition-colors"
                    >
                      JSON
                    </button>
                    <button
                      type="button"
                      onclick={() => exportMobileBotonera(bot)}
                      disabled={!$hasFullAccess}
                      title="Exportar botonera para la app móvil (incluye detalles y zonas)"
                      class="px-3 py-1.5 bg-emerald-700 hover:bg-emerald-600 disabled:opacity-40 disabled:cursor-not-allowed text-content-inverse text-xs rounded-lg transition-colors"
                    >
                      Móvil
                    </button>
                    <button
                      type="button"
                      onclick={() => exportBotoneraCsv(bot)}
                      disabled={!$hasFullAccess}
                      class="px-3 py-1.5 bg-cyan-700 hover:bg-cyan-600 disabled:opacity-40 disabled:cursor-not-allowed text-content-inverse text-xs rounded-lg transition-colors"
                    >
                      CSV
                    </button>
                    <button
                      type="button"
                      onclick={() => startRename(bot)}
                      class="p-2 text-content-dim hover:text-content hover:bg-surface-raised rounded-lg transition-colors"
                      title="Renombrar"
                    >
                      <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                        <path stroke-linecap="round" stroke-linejoin="round" d="m16.862 4.487 1.687-1.688a1.875 1.875 0 1 1 2.652 2.652L10.582 16.07a4.5 4.5 0 0 1-1.897 1.13L6 18l.8-2.685a4.5 4.5 0 0 1 1.13-1.897l8.932-8.931Zm0 0L19.5 7.125" />
                      </svg>
                    </button>
                    <button
                      type="button"
                      onclick={() => deleteBot(bot)}
                      class="p-2 text-red-400 hover:text-red-300 hover:bg-red-900/30 rounded-lg transition-colors"
                      title="Eliminar"
                    >
                      <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                        <path stroke-linecap="round" stroke-linejoin="round" d="m14.74 9-.346 9m-4.788 0L9.26 9m9.968-3.21c.342.052.682.107 1.022.166m-1.022-.165L18.16 19.673a2.25 2.25 0 0 1-2.244 2.077H8.084a2.25 2.25 0 0 1-2.244-2.077L4.772 5.79m14.456 0a48.108 48.108 0 0 0-3.478-.397m-12 .562c.34-.059.68-.114 1.022-.165m0 0a48.11 48.11 0 0 1 3.478-.397m7.5 0v-.916c0-1.18-.91-2.164-2.09-2.201a51.964 51.964 0 0 0-3.32 0c-1.18.037-2.09 1.022-2.09 2.201v.916m7.5 0a48.667 48.667 0 0 0-7.5 0" />
                      </svg>
                    </button>
                  </div>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  {:else if view === 'edit-buttons'}
    <VisualButtonEditor buttons={editingButtons} detalleDefs={currentDetalleDefs} onsave={handleSave} oncancel={handleCancel} />
  {:else if view === 'edit-detalles'}
    <DetalleDefEditor defs={editingDetalleDefs} onsave={handleSaveDetalleDefs} oncancel={handleCancelDetalleDefs} />
  {/if}
</div>
