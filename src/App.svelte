<script lang="ts">
  import { onMount, onDestroy } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { getVersion } from '@tauri-apps/api/app'
  import { open, confirm, save } from '@tauri-apps/plugin-dialog'
  import { emit } from '@tauri-apps/api/event'
  import { get } from 'svelte/store'
  import { getCurrentWebviewWindow, WebviewWindow } from '@tauri-apps/api/webviewWindow'
  import type { Component } from 'svelte'
  import HomeScreen from './lib/components/HomeScreen.svelte'
  import ProjectManager from './lib/components/ProjectManager.svelte'
  import ButtonManager from './lib/components/ButtonManager.svelte'
  import HelpModal from './lib/components/HelpModal.svelte'
  import VideoPlayer from './lib/components/VideoPlayer.svelte'
  import ButtonPanel from './lib/components/ButtonPanel.svelte'
  import Timeline from './lib/components/Timeline.svelte'
  import ExportManager from './lib/components/ExportManager.svelte'
  import DrawingOverlay from './lib/components/DrawingOverlay.svelte'
  import EventListPanel from './lib/components/EventListPanel.svelte'
  import logo from './lib/assets/logo CALIDAD.png'
  import type { DrawingStroke } from './lib/types'
  import { videoPath } from './lib/stores/videoStore'
  import { events, filteredEvents, selectedEventIds, selectedFilters, toggleFilter, showFavoritesOnly, clearEventFilters } from './lib/stores/eventStore'
  import { currentProject, projects } from './lib/stores/projectStore'
  import type { Project, TagEvent, TagButton, Botonera, DetalleDef, Folder } from './lib/types'
  import { selectedBotoneraId, botoneras, currentBotoneraButtons } from './lib/stores/botoneraStore'
  import { floatingBotoneraOpen } from './lib/stores/floatingStore'
  import { activeEventId, segmentEndTime, projectStrokes } from './lib/stores/uiStore'
  import { setupMainWindowQuitHandler, setupBackgroundFlush, closeWindowMarked, defaultWindowRect, suspendGroupManagement } from './lib/stores/windowMonitor'
  import { getProfile } from './lib/stores/layoutProfiles'
  import { timelineZoom, zoomForProject, saveZoomForProject } from './lib/stores/timelineStore'
  import { EVT_PROJECTS_OPEN } from './lib/stores/syncBus'
  import { saveProject as persistProject, saveDrawing, deleteProjectPersist } from './lib/stores/persistence'
  import { refreshLicense, isBlocked, hasFullAccess } from './lib/stores/licenseStore'
  import SaveErrorBadge from './lib/components/SaveErrorBadge.svelte'
  import VideoRelinkModal from './lib/components/VideoRelinkModal.svelte'

  let label = $state('')
  try { label = getCurrentWebviewWindow().label } catch {}

  const WINDOW_COMPONENTS: Record<string, () => Promise<Component>> = {
    visor: () => import('./lib/components/VisorWindow.svelte').then(m => m.default),
    eventos: () => import('./lib/components/EventosWindow.svelte').then(m => m.default),
    botonera: () => import('./lib/components/BotoneraWindow.svelte').then(m => m.default),
    'botonera-flotante': () => import('./lib/components/FloatingBotonera.svelte').then(m => m.default),
    'panel-control': () => import('./lib/components/PanelControlWindow.svelte').then(m => m.default),
    exportar: () => import('./lib/components/ExportWindow.svelte').then(m => m.default),
  }
  let loadedWindow = $state<Component | null>(null)
  $effect(() => {
    const loader = WINDOW_COMPONENTS[label]
    if (!loader) { loadedWindow = null; return }
    let cancelled = false
    loader().then(c => { if (!cancelled) loadedWindow = c }).catch(e => console.error('Failed to load window component:', e))
    return () => { cancelled = true }
  })

  let screen = $state<'home' | 'analysis' | 'projects' | 'botoneras'>(
    (typeof sessionStorage !== 'undefined' ? sessionStorage.getItem('screen') as 'home' | 'analysis' | 'projects' | 'botoneras' : null) ?? 'home'
  )

  $effect(() => {
    try { sessionStorage.setItem('screen', screen) } catch {}
    if (import.meta.env.DEV && screen !== undefined) console.log('[SCUA] screen =', screen)
  })
  let prevScreen = $state('')
  $effect(() => {
    if (prevScreen && prevScreen === 'analysis' && screen !== 'analysis') {
      saveProject()
      currentProj = null
      currentProject.set(null)
      videoPath.set('')
      events.set([])
      selectedEventIds.set(new Set())
    }
    prevScreen = screen
  })
  let showExport = $state(false)
  let relinkMissingPath = $state('')
  let openMenu = $state<string | null>(null)
  let showVersionDialog = $state(false)
  let appVersion = $state('')
  let showHelpDialog = $state(false)
  let helpSection = $state('home')
  let showOpenProjectDialog = $state(false)
  let showNewBotoneraPrompt = $state(false)
  let newBotoneraName = $state('')
  let showExportProjectsDialog = $state(false)
  let showExportBotonerasDialog = $state(false)
  let exportSelectedProjectIds = $state(new Set<string>())
  let exportSelectedBotoneraIds = $state(new Set<string>())
  let pendingAnalysisStarted = $state(false)

  let timelineHeight = $state(180)
  let bottomView = $state<'timeline' | 'botonera' | 'dibujo'>('timeline')
  $effect(() => {
    if (import.meta.env.DEV && bottomView) console.log('[SCUA] bottomView =', bottomView)
  })
  let rowDragging = $state<{ startY: number; startVal: number } | null>(null)
  let colDragging = $state<{ startX: number; startW: number } | null>(null)
  let showNewProject = $state(false)
  let newProjectName = $state('')
  let newProjectSeason = $state('')
  let newProjectComments = $state('')
  let newProjectFolder = $state('')
  let folders = $state<Folder[]>([])
  let folderOptions = $derived.by(() => {
    const opts: { id: string; name: string; depth: number }[] = []
    const visit = (parentId: string | null, depth: number) => {
      for (const f of folders.filter(f => (f.parent_id ?? null) === parentId)) {
        opts.push({ id: f.id, name: f.name, depth })
        visit(f.id, depth + 1)
      }
    }
    visit(null, 0)
    return opts
  })
  let projectList = $state<Project[]>([])
  let currentProj = $state<Project | null>(null)
  let errorMsg = $state('')
  let savedFeedback = $state(false)
  let showDrawing = $state(false)
  let drawingStrokes = $state<DrawingStroke[]>([])
  $effect(() => {
    if (!$activeEventId && showDrawing) {
      showDrawing = false
      if (bottomView === 'dibujo') bottomView = 'timeline'
    }
  })
  let detalleDefs = $state<DetalleDef[]>([])
  let eventListPanelWidth = $state(220)
  let flushCleanup: (() => void) | undefined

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
      clearEventFilters()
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

  onMount(async () => {
    flushCleanup = setupBackgroundFlush()
    await loadProjects()
    await loadFolders()
    setupMainWindowQuitHandler()
    try { appVersion = await getVersion() } catch {}
    await refreshLicense()
  })

  onDestroy(() => {
    flushCleanup?.()
  })

  $effect(() => {
    if ($floatingBotoneraOpen && bottomView === 'botonera') {
      bottomView = 'timeline'
    }
  })

  function navigate(target: string) {
    if (target === 'analysis') {
      if (get(isBlocked)) return
      openAnalysisWindows()
    } else if (target === 'projects' || target === 'botoneras') {
      screen = target
    }
  }

  async function loadProjects() {
    try {
      const projs = await invoke<Project[]>('get_projects')
      projectList = projs
      projects.set(projs)
    } catch (e) {
      console.error('Failed to load projects:', e)
    }
  }

  async function loadFolders() {
    try {
      folders = await invoke<Folder[]>('get_folders')
    } catch (e) {
      console.error('Failed to load folders:', e)
    }
  }

  function openNewProjectDialog() {
    newProjectName = ''
    newProjectSeason = ''
    newProjectComments = ''
    newProjectFolder = ''
    loadFolders()
    showNewProject = true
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
      source_type: 'file',
      folder_id: newProjectFolder || undefined,
    }

    try {
      await invoke('create_project', { project: proj })
      await loadProjects()
      await loadProject(proj)
      showNewProject = false
      newProjectName = ''
      newProjectSeason = ''
      newProjectComments = ''
      newProjectFolder = ''
    } catch (e) {
      errorMsg = `Error: ${e}`
    }
  }

  async function loadProject(proj: Project) {
    currentProj = proj
    currentProject.set(proj)
    videoPath.set(proj.video_path)
    try {
      if (proj.video_path && !(await invoke<boolean>('path_exists', { path: proj.video_path }))) {
        relinkMissingPath = proj.video_path
      }
    } catch {}
    try { sessionStorage.setItem('currentProjId', proj.id) } catch {}
    try { localStorage.setItem('scua:lastProjectId', proj.id) } catch {}

    timelineZoom.set(zoomForProject(proj.id))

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
      let botId = proj.botonera_id ?? $selectedBotoneraId
      if (!botId && bList.length > 0) {
        botId = bList[0].id
      }
      if (botId) {
        selectedBotoneraId.set(botId)
        currentProj = { ...currentProj, botonera_id: botId }
        const [btns, defs] = await Promise.all([
          invoke<TagButton[]>('get_buttons', { botoneraId: botId }),
          invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: botId }),
        ])
        currentBotoneraButtons.set(btns)
        detalleDefs = defs
        emit('botonera:init', {
          buttons: get(currentBotoneraButtons),
          activeRecordings: {},
        })
      }
    } catch {
      currentBotoneraButtons.set([])
      detalleDefs = []
      emit('botonera:init', {
        buttons: get(currentBotoneraButtons),
        activeRecordings: {},
      })
    }

    clearEventFilters()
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

  async function toggleDrawing() {
    if (!currentProj || !$activeEventId) return
    if (!showDrawing) {
      try {
        const json = await invoke<string | null>('get_drawing', { projectId: currentProj.id })
        drawingStrokes = json ? JSON.parse(json) : []
        projectStrokes.set(drawingStrokes)
      } catch {}
    }
    showDrawing = !showDrawing
    if (!showDrawing && bottomView === 'dibujo') bottomView = 'timeline'
  }

  function startRowDrag(e: MouseEvent) {
    rowDragging = { startY: e.clientY, startVal: timelineHeight }
    e.preventDefault()
  }

  function startColDrag(e: MouseEvent) {
    colDragging = { startX: e.clientX, startW: eventListPanelWidth }
    e.preventDefault()
  }

  function onDragMove(e: MouseEvent) {
    if (rowDragging) {
      timelineHeight = Math.max(0, rowDragging.startVal - (e.clientY - rowDragging.startY))
      return
    }
    if (colDragging) {
      eventListPanelWidth = Math.max(0, Math.min(600, colDragging.startW + (e.clientX - colDragging.startX)))
      return
    }
  }

  function stopDrag() {
    rowDragging = null
    colDragging = null
  }

  async function handleDrawingSave(strokes: DrawingStroke[]) {
    if (!currentProj) return
    drawingStrokes = strokes
    projectStrokes.set(strokes)
    saveDrawing(currentProj.id, JSON.stringify(strokes))
    showDrawing = false
  }

  async function saveProject() {
    if (!currentProj) return
    saveZoomForProject(currentProj.id, get(timelineZoom))
    persistProject(currentProj)
  }

  async function saveProjectWithFeedback() {
    if (!currentProj) return
    await saveProject()
    savedFeedback = true
    setTimeout(() => savedFeedback = false, 2000)
  }

  async function openProject(proj: Project) {
    await loadProject(proj)
    screen = 'analysis'
  }

  async function exportProjectFromMenu() {
    if (!currentProj) return
    if (!get(hasFullAccess)) return
    try {
      const path = await save({
        defaultPath: `${currentProj.name}.json`,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      })
      if (!path) return
      const events = await invoke<TagEvent[]>('get_events', { projectId: currentProj.id })
      const bList = await invoke<Botonera[]>('get_botoneras')
      const botId = bList.length > 0 ? bList[0].id : ''
      const buttons = botId ? await invoke<TagButton[]>('get_buttons', { botoneraId: botId }) : []
      const payload = JSON.stringify({ project: currentProj, events, buttons }, null, 2)
      await invoke('write_export_file', { path, content: payload })
    } catch (e) {
      console.error('Export failed:', e)
    }
  }

  async function importProjectFromMenu() {
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      })
      if (!path) return
      const content = await invoke<string>('read_file', { path })
      const data = JSON.parse(content)
      if (!data.project || !data.events) return
      const existing = await invoke<Project[]>('get_projects')
      if (existing.some(p => p.name === data.project.name)) {
        if (!(await confirm(`Ya existe un proyecto llamado "${data.project.name}". ¿Importar de todas formas?`))) return
      }
      data.project.id = crypto.randomUUID()
      data.project.folder_id = undefined
      await invoke('create_project', { project: data.project })
      for (const evt of data.events) {
        evt.project_id = data.project.id
        evt.id = crypto.randomUUID()
        await invoke('add_event', { event: evt })
      }
      if (data.buttons && data.buttons.length > 0) {
        const bList = await invoke<Botonera[]>('get_botoneras')
        const botId = bList.length > 0 ? bList[0].id : ''
        if (botId) {
          await invoke('save_buttons', { botoneraId: botId, buttons: data.buttons })
        }
      }
      await loadProjects()
    } catch (e) {
      console.error('Import failed:', e)
    }
  }

  async function importBotoneraFromMenu() {
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      })
      if (!path) return
      const content = await invoke<string>('read_file', { path })
      const data = JSON.parse(content)
      const items = Array.isArray(data) ? data : [data]
      for (const item of items) {
        if (!item.name || !Array.isArray(item.buttons)) continue
        const bot = await invoke<Botonera>('create_botonera', { name: item.name })
        await invoke('save_buttons', { botoneraId: bot.id, buttons: item.buttons })
        if (Array.isArray(item.detalleDefs)) {
          await invoke('save_detalle_defs', { botoneraId: bot.id, defs: item.detalleDefs })
        }
      }
    } catch (e) {
      console.error('Failed to import botonera:', e)
    }
  }

  async function exportBotoneraFromMenu() {
    if (!get(hasFullAccess)) return
    try {
      const bList = await invoke<Botonera[]>('get_botoneras')
      if (bList.length === 0) return
      const bot = bList[0]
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
      await invoke('write_export_file', { path, content: data })
    } catch (e) {
      console.error('Failed to export botonera:', e)
    }
  }

  async function createBotoneraFromMenu() {
    if (!newBotoneraName.trim()) return
    try {
      await invoke<Botonera>('create_botonera', { name: newBotoneraName.trim() })
      newBotoneraName = ''
      showNewBotoneraPrompt = false
    } catch (e) {
      console.error('Failed to create botonera:', e)
    }
  }

  async function exportSelectedProjects() {
    const ids = [...exportSelectedProjectIds]
    if (ids.length === 0) return
    if (!get(hasFullAccess)) return
    const path = await save({
      defaultPath: 'proyectos-export.json',
      filters: [{ name: 'JSON', extensions: ['json'] }],
    })
    if (!path) return
    try {
      const selected = projectList.filter(p => ids.includes(p.id))
      const data = []
      for (const proj of selected) {
        const events = await invoke<TagEvent[]>('get_events', { projectId: proj.id })
        data.push({ project: proj, events })
      }
      await invoke('write_export_file', { path, content: JSON.stringify(data, null, 2) })
    } catch (e) {
      console.error('Export failed:', e)
    }
    showExportProjectsDialog = false
    exportSelectedProjectIds = new Set()
  }

  async function openAnalysisWindows() {
    const rect = selectedLayoutRect('panel-control')
    try {
      const win = new WebviewWindow('panel-control', {
        url: '/',
        title: 'SCUA - Análisis',
        width: rect?.w ?? 1280,
        height: rect?.h ?? 280,
        x: rect?.x ?? 0,
        y: rect?.y ?? 740,
        decorations: true,
        resizable: true,
      })
      win.once('tauri://created', () => {
        void win.setFocus()
      })
    } catch (e) {
      console.error(`Failed to open window panel-control:`, e)
    }
  }

  function selectedLayoutRect(label: string) {
    const selected = getProfile(getSelectedLayoutId())
    return selected?.windows.find(r => r.label === label) ?? defaultWindowRect(label)
  }

  function getSelectedLayoutId(): string {
    try { return localStorage.getItem('scua:selected-layout') ?? '' } catch { return '' }
  }

  async function analyzeProject(proj: Project) {
    try {
      const existing = await WebviewWindow.getByLabel('panel-control')
      if (existing) {
        try { await emit(EVT_PROJECTS_OPEN, { projectId: proj.id }) } catch {}
        try { await existing.setFocus() } catch {}
        return
      }
      try { localStorage.setItem('scua:open-project', proj.id) } catch {}
      const rect = selectedLayoutRect('panel-control')
      const win = new WebviewWindow('panel-control', {
        url: '/',
        title: 'SCUA - Análisis',
        width:  rect?.w ?? 1280,
        height: rect?.h ?? 280,
        x:      rect?.x ?? 0,
        y:      rect?.y ?? 740,
        decorations: true,
        resizable: true,
      })
      win.once('tauri://created', () => {
        void win.setFocus()
      })
    } catch (e) {
      console.error('Failed to open project for analysis:', e)
    }
  }

  async function exportSelectedBotoneras() {
    const ids = [...exportSelectedBotoneraIds]
    if (ids.length === 0) return
    if (!get(hasFullAccess)) return
    const path = await save({
      defaultPath: 'botoneras-export.json',
      filters: [{ name: 'JSON', extensions: ['json'] }],
    })
    if (!path) return
    try {
      const bList = await invoke<Botonera[]>('get_botoneras')
      const selected = bList.filter(b => ids.includes(b.id))
      const data = []
      for (const bot of selected) {
        const [btns, defs] = await Promise.all([
          invoke<TagButton[]>('get_buttons', { botoneraId: bot.id }),
          invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: bot.id }),
        ])
        data.push({ name: bot.name, buttons: btns, detalleDefs: defs })
      }
      await invoke('write_export_file', { path, content: JSON.stringify(data, null, 2) })
    } catch (e) {
      console.error('Export failed:', e)
    }
    showExportBotonerasDialog = false
    exportSelectedBotoneraIds = new Set()
  }
</script>

<svelte:window onmousemove={onDragMove} onmouseup={stopDrag} />

{#if label === 'botonera-flotante'}
  <div class="h-screen w-screen">
    {#each [loadedWindow] as C}
      {#if C}<C />{/if}
    {/each}
  </div>  {:else if label === 'visor' || label === 'eventos' || label === 'botonera' || label === 'panel-control' || label === 'exportar'}
  {#each [loadedWindow] as C}
    {#if C}<C />{/if}
  {/each}
{:else}
  <div class="h-screen w-screen bg-surface text-content flex flex-col overflow-hidden">
    <SaveErrorBadge />
    <!-- Menu bar -->
    <div class="bg-surface-alt border-b border-border-light px-2 py-0.5 flex items-center gap-1 text-xs flex-shrink-0">
      <img src={logo} alt="SCUA" class="h-5 mr-1" />
      {#if screen === 'home'}
        <div class="relative">
          <button
            type="button"
            onclick={() => openMenu = openMenu === 'archivo' ? null : 'archivo'}
            onmouseenter={() => { if (openMenu && openMenu !== 'archivo') openMenu = 'archivo' }}
            class="px-2 py-0.5 rounded transition-colors"
            class:bg-surface-raised={openMenu === 'archivo'}
            class:text-content={openMenu === 'archivo'}
            class:text-content-secondary={openMenu !== 'archivo'}
            class:hover:bg-surface-raised={openMenu !== 'archivo'}
          >Archivo</button>
          {#if openMenu === 'archivo'}
            <div class="absolute top-full left-0 mt-0.5 bg-surface-alt border border-border rounded shadow-xl z-50 py-1 min-w-[160px]">
              <button onclick={() => { openMenu = null; navigate('analysis') }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Análisis</button>
              <button onclick={() => { openMenu = null; screen = 'projects' }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Proyectos</button>
              <button onclick={() => { openMenu = null; screen = 'botoneras' }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Botoneras</button>
              <hr class="border-border my-1">
              <button onclick={() => { openMenu = null; try { getCurrentWebviewWindow().close() } catch { window.close() } }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Salir</button>
            </div>
          {/if}
        </div>
        <div class="relative">
          <button
            type="button"
            onclick={() => openMenu = openMenu === 'ver' ? null : 'ver'}
            onmouseenter={() => { if (openMenu && openMenu !== 'ver') openMenu = 'ver' }}
            class="px-2 py-0.5 rounded transition-colors"
            class:bg-surface-raised={openMenu === 'ver'}
            class:text-content={openMenu === 'ver'}
            class:text-content-secondary={openMenu !== 'ver'}
            class:hover:bg-surface-raised={openMenu !== 'ver'}
          >Ver</button>
          {#if openMenu === 'ver'}
            <div class="absolute top-full left-0 mt-0.5 bg-surface-alt border border-border rounded shadow-xl z-50 py-1 min-w-[160px]">
              <button onclick={() => { openMenu = null; helpSection = 'home'; showHelpDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Ayuda</button>
              <button onclick={() => { openMenu = null; showVersionDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Versión</button>
            </div>
          {/if}
        </div>
      {:else if screen === 'analysis'}
        <div class="relative">
          <button
            type="button"
            onclick={() => openMenu = openMenu === 'archivo' ? null : 'archivo'}
            onmouseenter={() => { if (openMenu && openMenu !== 'archivo') openMenu = 'archivo' }}
            class="px-2 py-0.5 rounded transition-colors"
            class:bg-surface-raised={openMenu === 'archivo'}
            class:text-content={openMenu === 'archivo'}
            class:text-content-secondary={openMenu !== 'archivo'}
            class:hover:bg-surface-raised={openMenu !== 'archivo'}
          >Archivo</button>
          {#if openMenu === 'archivo'}
            <div class="absolute top-full left-0 mt-0.5 bg-surface-alt border border-border rounded shadow-xl z-50 py-1 min-w-[160px]">
              <button onclick={() => { openMenu = null; openNewProjectDialog() }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Nuevo Proyecto</button>
              <button onclick={() => { openMenu = null; showOpenProjectDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Abrir Proyecto</button>
              <button onclick={async () => { openMenu = null; await saveProjectWithFeedback() }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Guardar</button>
              <hr class="border-border my-1">
              <button onclick={async () => { openMenu = null; await saveProject(); screen = 'home' }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Volver</button>
            </div>
          {/if}
        </div>
        <div class="relative">
          <button
            type="button"
            onclick={() => openMenu = openMenu === 'herramientas' ? null : 'herramientas'}
            onmouseenter={() => { if (openMenu && openMenu !== 'herramientas') openMenu = 'herramientas' }}
            class="px-2 py-0.5 rounded transition-colors"
            class:bg-surface-raised={openMenu === 'herramientas'}
            class:text-content={openMenu === 'herramientas'}
            class:text-content-secondary={openMenu !== 'herramientas'}
            class:hover:bg-surface-raised={openMenu !== 'herramientas'}
          >Herramientas</button>
          {#if openMenu === 'herramientas'}
            <div class="absolute top-full left-0 mt-0.5 bg-surface-alt border border-border rounded shadow-xl z-50 py-1 min-w-[160px]">
              <button onclick={() => { openMenu = null; bottomView = 'timeline'; showDrawing = false }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Timeline</button>
              <button onclick={() => { openMenu = null; bottomView = 'botonera'; showDrawing = false }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Botonera</button>
              {#if $activeEventId}
                <button onclick={() => { openMenu = null; bottomView = 'dibujo'; showDrawing = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Dibujo</button>
              {/if}
              <hr class="border-border my-1">
              <button onclick={() => { openMenu = null; showExport = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Exportar</button>
            </div>
          {/if}
        </div>
        <div class="relative">
          <button
            type="button"
            onclick={() => openMenu = openMenu === 'ver' ? null : 'ver'}
            onmouseenter={() => { if (openMenu && openMenu !== 'ver') openMenu = 'ver' }}
            class="px-2 py-0.5 rounded transition-colors"
            class:bg-surface-raised={openMenu === 'ver'}
            class:text-content={openMenu === 'ver'}
            class:text-content-secondary={openMenu !== 'ver'}
            class:hover:bg-surface-raised={openMenu !== 'ver'}
          >Ver</button>
          {#if openMenu === 'ver'}
            <div class="absolute top-full left-0 mt-0.5 bg-surface-alt border border-border rounded shadow-xl z-50 py-1 min-w-[160px]">
              <button onclick={() => { openMenu = null; helpSection = 'analysis'; showHelpDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Ayuda</button>
              <button onclick={() => { openMenu = null; showVersionDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Versión</button>
            </div>
          {/if}
        </div>
      {:else if screen === 'projects'}
        <div class="relative">
          <button
            type="button"
            onclick={() => openMenu = openMenu === 'archivo' ? null : 'archivo'}
            onmouseenter={() => { if (openMenu && openMenu !== 'archivo') openMenu = 'archivo' }}
            class="px-2 py-0.5 rounded transition-colors"
            class:bg-surface-raised={openMenu === 'archivo'}
            class:text-content={openMenu === 'archivo'}
            class:text-content-secondary={openMenu !== 'archivo'}
            class:hover:bg-surface-raised={openMenu !== 'archivo'}
          >Archivo</button>
          {#if openMenu === 'archivo'}
            <div class="absolute top-full left-0 mt-0.5 bg-surface-alt border border-border rounded shadow-xl z-50 py-1 min-w-[160px]">
              <button onclick={() => { openMenu = null; openNewProjectDialog() }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Nuevo Proyecto</button>
              <button onclick={async () => { openMenu = null; await importProjectFromMenu(); await loadProjects() }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Importar Proyecto</button>
              <button onclick={() => { openMenu = null; showExportProjectsDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Exportar Proyecto</button>
              <hr class="border-border my-1">
              <button onclick={async () => { openMenu = null; await saveProject(); screen = 'home' }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Volver</button>
            </div>
          {/if}
        </div>
        <div class="relative">
          <button
            type="button"
            onclick={() => openMenu = openMenu === 'ver' ? null : 'ver'}
            onmouseenter={() => { if (openMenu && openMenu !== 'ver') openMenu = 'ver' }}
            class="px-2 py-0.5 rounded transition-colors"
            class:bg-surface-raised={openMenu === 'ver'}
            class:text-content={openMenu === 'ver'}
            class:text-content-secondary={openMenu !== 'ver'}
            class:hover:bg-surface-raised={openMenu !== 'ver'}
          >Ver</button>
          {#if openMenu === 'ver'}
            <div class="absolute top-full left-0 mt-0.5 bg-surface-alt border border-border rounded shadow-xl z-50 py-1 min-w-[160px]">
              <button onclick={() => { openMenu = null; helpSection = 'projects'; showHelpDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Ayuda</button>
              <button onclick={() => { openMenu = null; showVersionDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Versión</button>
            </div>
          {/if}
        </div>
      {:else if screen === 'botoneras'}
        <div class="relative">
          <button
            type="button"
            onclick={() => openMenu = openMenu === 'archivo' ? null : 'archivo'}
            onmouseenter={() => { if (openMenu && openMenu !== 'archivo') openMenu = 'archivo' }}
            class="px-2 py-0.5 rounded transition-colors"
            class:bg-surface-raised={openMenu === 'archivo'}
            class:text-content={openMenu === 'archivo'}
            class:text-content-secondary={openMenu !== 'archivo'}
            class:hover:bg-surface-raised={openMenu !== 'archivo'}
          >Archivo</button>
          {#if openMenu === 'archivo'}
            <div class="absolute top-full left-0 mt-0.5 bg-surface-alt border border-border rounded shadow-xl z-50 py-1 min-w-[160px]">
              <button onclick={() => { openMenu = null; showNewBotoneraPrompt = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Nueva Botonera</button>
              <button onclick={async () => { openMenu = null; await importBotoneraFromMenu() }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Importar Botonera</button>
              <button onclick={() => { openMenu = null; showExportBotonerasDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Exportar Botonera</button>
              <hr class="border-border my-1">
              <button onclick={async () => { openMenu = null; screen = 'home' }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Volver</button>
            </div>
          {/if}
        </div>
        <div class="relative">
          <button
            type="button"
            onclick={() => openMenu = openMenu === 'ver' ? null : 'ver'}
            onmouseenter={() => { if (openMenu && openMenu !== 'ver') openMenu = 'ver' }}
            class="px-2 py-0.5 rounded transition-colors"
            class:bg-surface-raised={openMenu === 'ver'}
            class:text-content={openMenu === 'ver'}
            class:text-content-secondary={openMenu !== 'ver'}
            class:hover:bg-surface-raised={openMenu !== 'ver'}
          >Ver</button>
          {#if openMenu === 'ver'}
            <div class="absolute top-full left-0 mt-0.5 bg-surface-alt border border-border rounded shadow-xl z-50 py-1 min-w-[160px]">
              <button onclick={() => { openMenu = null; helpSection = 'botoneras'; showHelpDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Ayuda</button>
              <button onclick={() => { openMenu = null; showVersionDialog = true }} class="block w-full text-left px-3 py-1.5 hover:bg-surface-hover whitespace-nowrap">Versión</button>
            </div>
          {/if}
        </div>
      {/if}
      <div class="ml-auto flex items-center gap-2">
        {#if savedFeedback}
          <span class="text-green-400 text-xs animate-pulse">✓ Guardado</span>
        {/if}
      </div>
    </div>
    {#if openMenu}
      <div class="fixed inset-0 z-40" role="presentation" onclick={() => openMenu = null}></div>
    {/if}
    
    {#if screen === 'home'}
      <HomeScreen onNavigate={navigate} />
    {:else if screen === 'analysis'}
    <header class="bg-surface-alt border-b border-border-light px-4 py-2 flex items-center justify-between flex-shrink-0">
      <div class="flex items-center gap-3">
        <button
          type="button"
          onclick={() => screen = 'home'}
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

      <div class="flex items-center gap-2">
        <select
          class="bg-surface-raised text-content text-sm rounded-lg px-3 py-1.5 border border-border max-w-48"
          onchange={(e) => {
            const id = (e.target as HTMLSelectElement).value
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

        <button
          type="button"
          onclick={() => openNewProjectDialog()}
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
      </div>
    </header>

    <div class="flex-1 flex flex-col overflow-hidden" class:select-none={rowDragging !== null || colDragging !== null}>
        <div class="flex-1 flex overflow-hidden">
          {#if currentProj}
            <EventListPanel
              botoneraCodes={codeFilters}
              {detalleDefs}
              panelWidth={eventListPanelWidth}
            />
            <div
              class="w-1 flex-shrink-0 cursor-col-resize hover:bg-primary transition-colors select-none"
              role="presentation"
              onmousedown={startColDrag}
            ></div>
          {/if}
          <div class="flex-1 bg-surface-video relative min-h-0">
            <VideoPlayer />
            {#if currentProj}
              <DrawingOverlay
                projectId={currentProj.id}
                initialStrokes={drawingStrokes}
                enabled={showDrawing}
                onSave={handleDrawingSave}
                onClose={() => { showDrawing = false; if (bottomView === 'dibujo') bottomView = 'timeline' }}
              />
            {/if}
          </div>
        </div>

        <div
          class="h-1.5 bg-surface-raised hover:bg-primary cursor-row-resize flex-shrink-0 transition-colors active:bg-primary-hover"
          role="presentation"
          onmousedown={startRowDrag}
        ></div>

        <div class="bg-surface-alt border-t border-border-light flex-shrink-0 flex flex-col" style="height: {timelineHeight}px">
          <div class="flex items-center justify-between px-2 py-1 border-b border-border-light flex-shrink-0">
            <div class="flex items-center gap-1">
              <button
                type="button"
                onclick={() => { bottomView = 'timeline'; showDrawing = false }}
                class="text-xs px-2 py-0.5 rounded transition-colors"
                class:bg-primary-dark={bottomView === 'timeline'}
                class:text-content-inverse={bottomView === 'timeline'}
                class:text-content-muted={bottomView !== 'timeline'}
                class:hover:text-content={bottomView !== 'timeline'}
              >Timeline</button>
              <button
                type="button"
                onclick={() => { bottomView = 'botonera'; showDrawing = false }}
                class="text-xs px-2 py-0.5 rounded transition-colors"
                class:bg-primary-dark={bottomView === 'botonera'}
                class:text-content-inverse={bottomView === 'botonera'}
                class:text-content-muted={bottomView !== 'botonera'}
                class:hover:text-content={bottomView !== 'botonera'}
              >Botonera</button>
              {#if $activeEventId}
                <button
                  type="button"
                  onclick={() => { bottomView = 'dibujo'; showDrawing = true }}
                  class="text-xs px-2 py-0.5 rounded transition-colors"
                  class:bg-primary-dark={bottomView === 'dibujo'}
                  class:text-content-inverse={bottomView === 'dibujo'}
                  class:text-content-muted={bottomView !== 'dibujo'}
                  class:hover:text-content={bottomView !== 'dibujo'}
                  disabled={!currentProj}
                >Dibujo</button>
              {/if}
              <button
                type="button"
                onclick={() => showExport = true}
                class="text-xs px-2 py-0.5 rounded transition-colors bg-green-600 hover:bg-green-500 text-content-inverse"
                disabled={!currentProj}
              >Exportar</button>
            </div>
            <div class="flex flex-wrap gap-1 items-center">
              {#each codeFilters as filter}
                <button
                  type="button"
                  onclick={() => toggleFilter(filter.code)}
                  class="text-xs px-2 py-0.5 rounded-full border-2 font-medium transition-all"
                  style="border-color: {filter.color}; color: {$selectedFilters.has(filter.code) ? 'white' : filter.color}; background: {$selectedFilters.has(filter.code) ? filter.color : 'transparent'}; box-shadow: {$selectedFilters.has(filter.code) ? '0 0 8px ' + filter.color + '88' : 'none'};"
                ><span class="mr-1.5 text-[10px] opacity-80">{codeCounts[filter.code] ?? 0}</span>{filter.code}</button>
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
              ><span class="mr-1 text-[10px] opacity-80">{favoriteCount}</span>★ Favoritos</button>
            </div>
          </div>
          <div class="flex-1 overflow-hidden">
            <div class:hidden={bottomView !== 'timeline'} class="h-full">
              <Timeline {codeFilters} />
            </div>
            <div class:hidden={bottomView !== 'botonera'} class="h-full">
              <ButtonPanel />
            </div>
            <div class:hidden={bottomView !== 'dibujo'} class="flex items-center justify-center h-full text-xs text-content-dim">
                Dibujo activo — haz clic en <span class="text-primary mx-1">Timeline</span> o <span class="text-primary mx-1">Botonera</span> para cerrar
              </div>
          </div>
        </div>
    </div>
  {:else if screen === 'projects'}
  <ProjectManager onBack={() => screen = 'home'} onAnalyze={analyzeProject} />
  {:else if screen === 'botoneras'}
  <ButtonManager onBack={() => screen = 'home'} />
  {/if}
  </div>
{/if}

{#if showNewProject}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) showNewProject = false }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[420px] max-h-[85vh] flex flex-col" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="flex-shrink-0 px-6 pt-5 pb-3 text-lg font-semibold text-content">Nuevo Proyecto</h2>

      <div class="overflow-y-auto px-6 pb-4 min-h-0">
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

          <div>
            <label for="projectFolder" class="block text-sm text-content-secondary mb-1">Carpeta <span class="text-content-muted">(opcional)</span></label>
            <select
              id="projectFolder"
              bind:value={newProjectFolder}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            >
              <option value="">Sin carpeta</option>
              {#each folderOptions as o (o.id)}
                <option value={o.id}>{'\u00A0\u00A0'.repeat(o.depth)}{o.name}</option>
              {/each}
            </select>
          </div>

          {#if errorMsg}
            <p class="text-red-400 text-xs">{errorMsg}</p>
          {/if}

          <p class="text-xs text-content-dim">Se abrirá el selector de archivos para elegir el video.</p>
        </div>
      </div>

      <div class="flex-shrink-0 flex gap-2 px-6 pb-5">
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
{/if}

{#if showExportProjectsDialog}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) { showExportProjectsDialog = false; exportSelectedProjectIds = new Set() } }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[420px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="text-lg font-semibold text-content mb-4">Exportar Proyectos</h2>
      {#if projectList.length === 0}
        <p class="text-sm text-content-dim">No hay proyectos.</p>
      {:else}
        <div class="space-y-1 max-h-60 overflow-auto">
          {#each projectList as proj (proj.id)}
            <label class="flex items-center gap-2 px-2 py-1.5 hover:bg-surface-raised rounded cursor-pointer">
              <input
                type="checkbox"
                checked={exportSelectedProjectIds.has(proj.id)}
                onchange={() => {
                  const next = new Set(exportSelectedProjectIds)
                  if (next.has(proj.id)) next.delete(proj.id)
                  else next.add(proj.id)
                  exportSelectedProjectIds = next
                }}
                class="accent-primary"
              />
              <span class="text-sm text-content">{proj.name}</span>
            </label>
          {/each}
        </div>
      {/if}
      <div class="flex gap-2 mt-4">
        <button onclick={exportSelectedProjects} disabled={exportSelectedProjectIds.size === 0} class="flex-1 py-2 bg-primary hover:bg-primary-hover disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm transition-colors">Exportar seleccionados ({exportSelectedProjectIds.size})</button>
        <button onclick={() => { showExportProjectsDialog = false; exportSelectedProjectIds = new Set() }} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">Cancelar</button>
      </div>
    </div>
  </div>
{/if}

{#if showExportBotonerasDialog}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) { showExportBotonerasDialog = false; exportSelectedBotoneraIds = new Set() } }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[420px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="text-lg font-semibold text-content mb-4">Exportar Botoneras</h2>
      {#if $botoneras.length === 0}
        <p class="text-sm text-content-dim">No hay botoneras.</p>
      {:else}
        <div class="space-y-1 max-h-60 overflow-auto">
          {#each $botoneras as bot (bot.id)}
            <label class="flex items-center gap-2 px-2 py-1.5 hover:bg-surface-raised rounded cursor-pointer">
              <input
                type="checkbox"
                checked={exportSelectedBotoneraIds.has(bot.id)}
                onchange={() => {
                  const next = new Set(exportSelectedBotoneraIds)
                  if (next.has(bot.id)) next.delete(bot.id)
                  else next.add(bot.id)
                  exportSelectedBotoneraIds = next
                }}
                class="accent-primary"
              />
              <span class="text-sm text-content">{bot.name}</span>
            </label>
          {/each}
        </div>
      {/if}
      <div class="flex gap-2 mt-4">
        <button onclick={exportSelectedBotoneras} disabled={exportSelectedBotoneraIds.size === 0} class="flex-1 py-2 bg-primary hover:bg-primary-hover disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm transition-colors">Exportar seleccionados ({exportSelectedBotoneraIds.size})</button>
        <button onclick={() => { showExportBotonerasDialog = false; exportSelectedBotoneraIds = new Set() }} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">Cancelar</button>
      </div>
    </div>
  </div>
{/if}

<ExportManager show={showExport} onclose={() => { showExport = false; loadProjects() }} botoneraCodes={codeFilters} {detalleDefs} />

<VideoRelinkModal open={relinkMissingPath !== ''} missingPath={relinkMissingPath} onclose={() => relinkMissingPath = ''} />

{#if showVersionDialog}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) showVersionDialog = false }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[380px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <div class="flex items-center gap-4 mb-4">
        <img src={logo} alt="SCUA" class="h-14" />
        <div>
          <h2 class="text-lg font-bold text-content">SCUA</h2>
          <p class="text-xs text-content-muted">{appVersion ? `v${appVersion}` : '…'}</p>
        </div>
      </div>
      <p class="text-sm text-content-secondary">Sports Competition Unit Analyzer</p>
      <p class="text-xs text-content-muted mt-2">Aplicación para etiquetado y análisis de video deportivo.</p>
      <button onclick={() => showVersionDialog = false} class="w-full mt-4 py-2 bg-primary hover:bg-primary-hover text-content-inverse rounded-lg text-sm transition-colors">Cerrar</button>
    </div>
  </div>
{/if}

<HelpModal show={showHelpDialog} section={helpSection} onclose={() => showHelpDialog = false} />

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
              onclick={() => { showOpenProjectDialog = false; openMenu = null; openProject(proj) }}
              class="block w-full text-left px-3 py-2 hover:bg-surface-raised rounded-lg transition-colors text-sm text-content"
            >{proj.name}</button>
          {/each}
        </div>
      {/if}
      <button onclick={() => showOpenProjectDialog = false} class="w-full mt-4 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">Cancelar</button>
    </div>
  </div>
{/if}

{#if showNewBotoneraPrompt}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) { showNewBotoneraPrompt = false; newBotoneraName = '' } }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[360px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="text-lg font-semibold text-content mb-4">Nueva Botonera</h2>
      <input
        type="text"
        bind:value={newBotoneraName}
        placeholder="Nombre de la botonera"
        class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
        onkeydown={(e) => { if (e.key === 'Enter') createBotoneraFromMenu() }}
      />
      <div class="flex gap-2 mt-4">
        <button onclick={createBotoneraFromMenu} disabled={!newBotoneraName.trim()} class="flex-1 py-2 bg-primary hover:bg-primary-hover disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm transition-colors">Crear</button>
        <button onclick={() => { showNewBotoneraPrompt = false; newBotoneraName = '' }} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">Cancelar</button>
      </div>
    </div>
  </div>
{/if}
