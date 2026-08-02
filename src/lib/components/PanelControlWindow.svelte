<script lang="ts">
  import { onMount, onDestroy, untrack } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { open, confirm, save } from '@tauri-apps/plugin-dialog'
  import Timeline from './Timeline.svelte'
  import { events, addEvent, selectedFilters, toggleFilter, showFavoritesOnly } from '../stores/eventStore'
  import { currentProject, projects } from '../stores/projectStore'
  import type { Project, TagEvent, TagButton, Botonera, DetalleDef } from '../types'
  import { selectedBotoneraId, botoneras, currentBotoneraButtons } from '../stores/botoneraStore'
  import { videoPath, currentTime } from '../stores/videoStore'
  import { selectedEventIds } from '../stores/eventStore'
  import { get } from 'svelte/store'
  import { emit, listen } from '@tauri-apps/api/event'
  import { setupQuitEmitter, setupSyncInitResponder, emitReady, setupBackgroundFlush, closeWindowsMarked } from '../stores/windowMonitor'
  import { saveEvent, saveProject as persistSaveProject, deleteProjectPersist } from '../stores/persistence'
  import SaveErrorBadge from './SaveErrorBadge.svelte'
  import { WebviewWindow, getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'

  let showFilters = $state(false)
  let showNewProject = $state(false)
  let showOpenProjectDialog = $state(false)
  let errorMsg = $state('')
  let savedFeedback = $state(false)

  let newProjectName = $state('')
  let newProjectSeason = $state('')
  let newProjectComments = $state('')

  let projectList = $state<Project[]>([])
  let currentProj = $state<Project | null>(null)
  let detalleDefs = $state<DetalleDef[]>([])

  let cleanups: (() => void)[] = []
  let activeRecordings = $state<Map<string, number>>(new Map())
  let pendingManualDetalles = $state<Map<string, Record<string, string>>>(new Map())
  let manualOrigin = $state<Map<string, { action: string; detallesJson?: string }>>(new Map())
  let recordingStateLoaded = false

  const LS_RECORDINGS = 'scua:recordings'
  const LS_PENDING_DETALLES = 'scua:pending-detalles'
  const LS_MANUAL_ORIGIN = 'scua:manual-origin'

  function persistRecordingState() {
    try {
      sessionStorage.setItem(LS_RECORDINGS, JSON.stringify([...activeRecordings]))
      sessionStorage.setItem(LS_PENDING_DETALLES, JSON.stringify([...pendingManualDetalles]))
      sessionStorage.setItem(LS_MANUAL_ORIGIN, JSON.stringify([...manualOrigin]))
    } catch {}
  }

  function restoreRecordingState() {
    try {
      const rec = sessionStorage.getItem(LS_RECORDINGS)
      if (rec) activeRecordings = new Map(JSON.parse(rec))
      const pend = sessionStorage.getItem(LS_PENDING_DETALLES)
      if (pend) pendingManualDetalles = new Map(JSON.parse(pend))
      const orig = sessionStorage.getItem(LS_MANUAL_ORIGIN)
      if (orig) manualOrigin = new Map(JSON.parse(orig))
    } catch {
      activeRecordings = new Map()
      pendingManualDetalles = new Map()
      manualOrigin = new Map()
    }
    recordingStateLoaded = true
  }

  function clearRecordingState() {
    try {
      sessionStorage.removeItem(LS_RECORDINGS)
      sessionStorage.removeItem(LS_PENDING_DETALLES)
      sessionStorage.removeItem(LS_MANUAL_ORIGIN)
    } catch {}
  }

  async function selectBotonera(id: string) {
    selectedBotoneraId.set(id)
    currentProj = currentProj ? { ...currentProj, botonera_id: id } : null
    try {
      const [btns, defs] = await Promise.all([
        invoke<TagButton[]>('get_buttons', { botoneraId: id }),
        invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: id }),
      ])
      currentBotoneraButtons.set(btns)
      detalleDefs = defs
    } catch {
      currentBotoneraButtons.set([])
      detalleDefs = []
    }
    activeRecordings = new Map()
    emitBotoneraInit()
  }

  function emitBotoneraInit() {
    emit('botonera:init', {
      buttons: get(currentBotoneraButtons),
      activeRecordings: Object.fromEntries(activeRecordings),
    })
  }

  // Push recording state to botonera window and persist it for reload resilience
  $effect(() => {
    const rec = JSON.stringify([...activeRecordings])
    const pend = JSON.stringify([...pendingManualDetalles])
    const orig = JSON.stringify([...manualOrigin])
    rec; pend; orig
    if (!recordingStateLoaded) return
    untrack(() => {
      emit('botonera:recording', { activeRecordings: Object.fromEntries(activeRecordings) })
      persistRecordingState()
    })
  })

  async function handleTag(btn: TagButton, detalleValues?: Record<string, string>, fromLink?: boolean, origin?: { action: string; detalles?: Record<string, string> }) {
    const proj = get(currentProject)
    if (!proj || !get(videoPath)) return

    if (btn.mode === 'manual') {
      const existing = activeRecordings.get(btn.code)
      if (existing !== undefined) {
        const end = get(currentTime)
        const pending = pendingManualDetalles.get(btn.code)
        const recOrigin = manualOrigin.get(btn.code)
        const endOrigin = fromLink ? origin : undefined
        const event: TagEvent = {
          id: crypto.randomUUID(),
          project_id: proj.id,
          code: btn.code,
          label: btn.label || btn.code,
          color: btn.color,
          mode: btn.mode,
          start_time: existing,
          end_time: Math.max(existing + 0.5, end),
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
        activeRecordings.set(btn.code, get(currentTime))
        activeRecordings = new Map(activeRecordings)
        if (detalleValues) {
          pendingManualDetalles.set(btn.code, detalleValues)
          pendingManualDetalles = new Map(pendingManualDetalles)
        }
        const startOrigin = fromLink ? origin : undefined
        manualOrigin.set(btn.code, { action: startOrigin?.action ?? 'manual', detallesJson: startOrigin?.detalles ? JSON.stringify(startOrigin.detalles) : undefined })
        manualOrigin = new Map(manualOrigin)
      }
      if (!fromLink) triggerLinks(btn, detalleValues)
      return
    }

    if (btn.mode === 'etiqueta') {
      const t = get(currentTime)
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
      if (!fromLink) triggerLinks(btn, detalleValues)
      return
    }

    const now = get(currentTime)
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
    if (!fromLink) triggerLinks(btn, detalleValues)
  }

  function triggerLinks(btn: TagButton, detalleValues?: Record<string, string>) {
    let linkIds: string[]
    try { linkIds = JSON.parse(btn.links) } catch { return }
    const btns = get(currentBotoneraButtons)
    const origin = { action: btn.accion ?? '', detalles: detalleValues }
    for (const id of linkIds) {
      const target = btns.find(b => b.id === id)
      if (target) handleTag(target, undefined, true, origin)
    }
  }

  async function openSubWindows() {
    const wins = [
      { label: 'visor', title: 'Visor', url: '/', w: 960, h: 740, x: 320, y: 0, decorations: false },
      { label: 'eventos', title: 'Eventos', url: '/', w: 320, h: 740, x: 0, y: 0 },
      { label: 'botonera', title: 'Botonera', url: '/', w: 480, h: 400, x: 100, y: 100 },
    ]
    for (const cfg of wins) {
      try {
        const existing = await WebviewWindow.getByLabel(cfg.label)
        if (existing) continue
        new WebviewWindow(cfg.label, {
          url: cfg.url,
          title: cfg.title,
          width: cfg.w,
          height: cfg.h,
          x: cfg.x,
          y: cfg.y,
          decorations: cfg.decorations ?? true,
          resizable: true,
        })
      } catch (e) {
        console.error(`Failed to open window ${cfg.label}:`, e)
      }
    }
  }

  async function closeSubWindows() {
    await closeWindowsMarked(['visor', 'eventos', 'botonera'])
  }

  onMount(async () => {
    restoreRecordingState()
    emitReady()
    setupQuitEmitter()
    cleanups.push(setupSyncInitResponder())
    cleanups.push(setupBackgroundFlush())
    listen('botonera:ready', () => {
      emitBotoneraInit()
    }).then(u => cleanups.push(u))
    listen<{ button: TagButton; detalle_values?: Record<string, string> }>('botonera:click', (ev) => {
      handleTag(ev.payload.button, ev.payload.detalle_values)
    }).then(u => cleanups.push(u))
    await loadProjects()
  })

  onDestroy(() => {
    for (const fn of cleanups) fn()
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

  let codeCounts = $derived.by<Record<string, number>>(() => {
    const counts: Record<string, number> = {}
    for (const ev of $events) {
      counts[ev.code] = (counts[ev.code] ?? 0) + 1
    }
    return counts
  })

  let favoriteCount = $derived($events.filter(e => e.flagged).length)

  let prevCodeKeys = ''
  $effect(() => {
    const keys = codeFilters.map(f => f.code).sort().join(',')
    if (keys !== prevCodeKeys) {
      prevCodeKeys = keys
      selectedFilters.set(new Set())
    }
  })

  let prevBotId = ''
  $effect(() => {
    const id = $selectedBotoneraId
    if (id && id !== prevBotId) {
      prevBotId = id
      invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: id }).then(defs => { detalleDefs = defs }).catch(() => { detalleDefs = [] })
    }
  })

  async function loadProjects() {
    try {
      const projs = await invoke<Project[]>('get_projects')
      projectList = projs
      projects.set(projs)
    } catch (e) {
      console.error('Failed to load projects:', e)
    }
  }

  async function loadProject(proj: Project) {
    currentProj = proj
    currentProject.set(proj)
    videoPath.set(proj.video_path)
    try { sessionStorage.setItem('currentProjId', proj.id) } catch {}
    try { localStorage.setItem('scua:lastProjectId', proj.id) } catch {}

    try {
      const evts = await invoke<TagEvent[]>('get_events', { projectId: proj.id })
      events.set(evts)
      selectedEventIds.set(new Set())
    } catch (e) {
      console.error('Failed to load events:', e)
      events.set([])
    }

    try {
      const bList = await invoke<Botonera[]>('get_botoneras')
      botoneras.set(bList)
      let botId = proj.botonera_id ?? $selectedBotoneraId
      if (!botId && bList.length > 0) {
        botId = bList[0].id
      }
      if (botId) {
        await selectBotonera(botId)
      }
    } catch {
      currentBotoneraButtons.set([])
      detalleDefs = []
    }

    selectedFilters.set(new Set())
    openSubWindows()
  }

  async function saveProject() {
    if (!currentProj) return
    persistSaveProject(currentProj)
  }

  async function saveProjectWithFeedback() {
    if (!currentProj) return
    await saveProject()
    savedFeedback = true
    setTimeout(() => savedFeedback = false, 2000)
  }

  async function handleDeleteProject(proj: Project, e: MouseEvent) {
    e.stopPropagation()
    if (!(await confirm(`¿Eliminar proyecto "${proj.name}"?`))) return
    deleteProjectPersist(proj.id)
    if (currentProj?.id === proj.id) {
      currentProj = null
      currentProject.set(null)
      videoPath.set('')
      events.set([])
    }
    await loadProjects()
  }

  async function createNewProject() {
    if (!newProjectName.trim()) return
    errorMsg = ''

    const file = await open({
      multiple: false,
      filters: [{ name: 'Video', extensions: ['mp4', 'avi', 'mov', 'mkv', 'webm', 'm4v'] }],
    })
    if (!file) return

    const proj: Project = {
      id: crypto.randomUUID(),
      name: newProjectName.trim(),
      video_path: file,
      created_at: new Date().toISOString(),
      season: newProjectSeason.trim() || undefined,
      comments: newProjectComments.trim() || undefined,
    }

    try {
      await invoke('create_project', { project: proj })
      await loadProjects()
      await loadProject(proj)
      showNewProject = false
      newProjectName = ''
      newProjectSeason = ''
      newProjectComments = ''
    } catch (e) {
      errorMsg = `Error: ${e}`
    }
  }

  function openProject(proj: Project) {
    loadProject(proj)
  }

  async function goHome() {
    await closeSubWindows()
    clearRecordingState()
    try { sessionStorage.removeItem('currentProjId') } catch {}
    const win = getCurrentWebviewWindow()
    await win.destroy()
  }

  async function openExportWindow() {
    const cfg = { label: 'exportar', title: 'SCUA - Exportar', w: 640, h: 680, x: 300, y: 80 }
    try {
      const existing = await WebviewWindow.getByLabel(cfg.label)
      if (existing) { await existing.setFocus(); return }
      new WebviewWindow(cfg.label, {
        url: '/',
        title: cfg.title,
        width: cfg.w,
        height: cfg.h,
        x: cfg.x,
        y: cfg.y,
        decorations: true,
        resizable: true,
      })
    } catch (e) {
      console.error(`Failed to open window ${cfg.label}:`, e)
    }
  }
</script>

<div class="h-screen w-screen bg-surface text-content flex flex-col overflow-hidden">
  <SaveErrorBadge />
  <header class="bg-surface-alt border-b border-border-light px-4 py-2 flex items-center justify-between flex-shrink-0">
    <div class="flex items-center gap-3">
      <button
        type="button"
        onclick={goHome}
        class="text-content-dim hover:text-content transition-colors mr-1"
        title="Volver al inicio"
      >
        <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
          <path stroke-linecap="round" stroke-linejoin="round" d="M15 19l-7-7 7-7" />
        </svg>
      </button>
      <span class="text-primary font-bold text-lg">SCUA</span>
      <span class="text-content-dim font-normal text-base ml-2">/ Análisis</span>
      {#if currentProj}
        <span class="text-sm text-content-secondary ml-2">| {currentProj.name}</span>
      {/if}
    </div>

    <div class="flex items-center gap-1.5 flex-shrink-0">
      {#if currentProj}
        <button
          type="button"
          onclick={openExportWindow}
          class="px-3 py-1.5 bg-green-600 hover:bg-green-500 text-content-inverse text-sm rounded-lg transition-colors"
        >
          Exportar
        </button>
      {/if}
      <button
        type="button"
        onclick={() => showFilters = !showFilters}
        class="text-xs px-2 py-1 rounded border border-border bg-surface-raised hover:bg-surface-hover text-content-secondary transition-colors whitespace-nowrap"
        class:text-primary={showFilters}
        class:border-primary={showFilters}
      >▾ Filtros</button>
    </div>

    <div class="flex items-center gap-2">
      <select
        class="bg-surface-raised text-content text-sm rounded-lg px-3 py-1.5 border border-border max-w-48"
        onchange={(e) => {
          const id = (e.target as HTMLSelectElement).value
          if (!id) { closeSubWindows(); return }
          const proj = projectList.find(p => p.id === id)
          if (proj) loadProject(proj)
        }}
      >
        <option value="">-- Seleccionar proyecto --</option>
        {#each projectList as proj (proj.id)}
          <option value={proj.id} selected={currentProj?.id === proj.id}>
            {proj.name}
          </option>
        {/each}
      </select>

      {#if currentProj}
        <select
          class="bg-surface-raised text-content text-sm rounded-lg px-3 py-1.5 border border-border max-w-40"
          onchange={(e) => {
            const id = (e.target as HTMLSelectElement).value
            if (id) selectBotonera(id)
          }}
        >
          {#each $botoneras as bot (bot.id)}
            <option value={bot.id} selected={$selectedBotoneraId === bot.id}>
              {bot.name}
            </option>
          {/each}
        </select>
      {/if}

      <button
        type="button"
        onclick={() => showNewProject = true}
        class="px-3 py-1.5 bg-primary hover:bg-primary-hover text-content-inverse text-sm rounded-lg transition-colors"
      >
        + Nuevo
      </button>

      {#if currentProj}
        <button
          type="button"
          onclick={saveProject}
          class="px-3 py-1.5 bg-accent hover:bg-accent-hover text-content-inverse text-sm rounded-lg transition-colors"
          title="Guardar proyecto"
        >
          Guardar
        </button>
        <button
          type="button"
          onclick={() => { if (currentProj) handleDeleteProject(currentProj, new MouseEvent('click')) }}
          class="px-3 py-1.5 bg-red-700 hover:bg-red-600 text-content-inverse text-sm rounded-lg transition-colors"
        >
          Eliminar
        </button>
      {/if}

      <div class="ml-2">
        {#if savedFeedback}
          <span class="text-green-400 text-xs animate-pulse">✓ Guardado</span>
        {/if}
      </div>
    </div>
  </header>

  {#if showFilters}
    <div class="flex flex-wrap gap-1 items-center px-3 py-1 border-b border-border-light flex-shrink-0 bg-surface-alt">
      {#each codeFilters as filter}
        <button
          type="button"
          onclick={() => toggleFilter(filter.code)}
          class="text-xs px-2 py-0.5 rounded-full border-2 font-medium transition-all"
          style="border-color: {filter.color}; color: {$selectedFilters.has(filter.code) ? 'white' : filter.color}; background: {$selectedFilters.has(filter.code) ? filter.color : 'transparent'}; box-shadow: {$selectedFilters.has(filter.code) ? '0 0 8px ' + filter.color + '88' : 'none'};"
        >{filter.code} <span class="ml-1.5 text-[10px] opacity-80">{codeCounts[filter.code] ?? 0}</span></button>
      {/each}
      <button
        type="button"
        onclick={() => showFavoritesOnly.update(v => !v)}
        class="text-xs px-2 py-0.5 rounded-full border-2 font-medium transition-all"
        class:bg-yellow-500={$showFavoritesOnly}
        class:text-content-inverse={$showFavoritesOnly}
        class:border-yellow-500={$showFavoritesOnly}
        class:text-yellow-500={!$showFavoritesOnly}
        class:border-yellow-600={!$showFavoritesOnly}
      >★ Favoritos <span class="ml-1 text-[10px] opacity-80">{favoriteCount}</span></button>
    </div>
  {/if}

  <div class="flex-1 min-h-0">
    <Timeline {codeFilters} />
  </div>
</div>

{#if showNewProject}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) showNewProject = false }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[420px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="text-lg font-semibold text-content mb-4">Nuevo Proyecto</h2>

      <div class="space-y-4">
        <div>
          <label for="projectName" class="block text-sm text-content-secondary mb-1">Nombre del proyecto</label>
          <input
            id="projectName"
            type="text"
            bind:value={newProjectName}
            placeholder="Ej: Partido vs Rival FC"
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            onkeydown={(e) => e.key === 'Enter' && createNewProject()}
          />
        </div>

        <div>
          <label for="projectSeason" class="block text-sm text-content-secondary mb-1">Temporada <span class="text-content-muted">(opcional)</span></label>
          <input
            id="projectSeason"
            type="text"
            bind:value={newProjectSeason}
            placeholder="Ej: 2025-2026"
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
          />
        </div>

        <div>
          <label for="projectComments" class="block text-sm text-content-secondary mb-1">Comentarios <span class="text-content-muted">(opcional)</span></label>
          <textarea
            id="projectComments"
            bind:value={newProjectComments}
            placeholder="Notas adicionales..."
            rows="2"
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm resize-none"
          ></textarea>
        </div>

        {#if errorMsg}
          <p class="text-red-400 text-xs">{errorMsg}</p>
        {/if}

        <p class="text-xs text-content-dim">Se abrirá el selector de archivos para elegir el video.</p>

        <div class="flex gap-2">
          <button
            type="button"
            onclick={createNewProject}
            disabled={!newProjectName.trim()}
            class="flex-1 py-2 bg-primary hover:bg-primary-hover disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm font-medium transition-colors"
          >
            Crear y seleccionar video
          </button>
          <button type="button" onclick={() => showNewProject = false} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">
            Cancelar
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}

{#if showOpenProjectDialog}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) showOpenProjectDialog = false }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[420px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="text-lg font-semibold text-content mb-4">Abrir Proyecto</h2>
      {#if projectList.length === 0}
        <p class="text-sm text-content-dim">No hay proyectos disponibles.</p>
      {:else}
        <div class="space-y-1 max-h-60 overflow-auto">
          {#each projectList as proj (proj.id)}
            <button
              type="button"
              onclick={() => { showOpenProjectDialog = false; openProject(proj) }}
              class="block w-full text-left px-3 py-2 hover:bg-surface-raised rounded-lg transition-colors text-sm text-content"
            >{proj.name}</button>
          {/each}
        </div>
      {/if}
      <button onclick={() => showOpenProjectDialog = false} class="w-full mt-4 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">Cancelar</button>
    </div>
  </div>
{/if}

<style>
  :global(body) {
    margin: 0;
    overflow: hidden;
  }
</style>
