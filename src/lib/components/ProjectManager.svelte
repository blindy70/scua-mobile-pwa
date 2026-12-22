<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { open, confirm, save } from '@tauri-apps/plugin-dialog'
  import { readTextFile } from '@tauri-apps/plugin-fs'
  import type { Project, TagEvent, TagButton, Botonera, Folder, DetalleDef } from '../types'
  import LiveLogImportModal from './LiveLogImportModal.svelte'
  import { hasFullAccess } from '../stores/licenseStore'
  import { get } from 'svelte/store'

  // Formato del fichero de respaldo masivo. Solo lectura de la BD: nunca se
  // crean/actualizan/borran proyectos, eventos ni carpetas al exportar.
  interface ProjectsBackup {
    format: 'scua-projects-backup'
    version: number
    exported_at: string
    scope: { type: 'all' } | { type: 'folder'; folder_id: string; folder_path: string }
    folders: Folder[]
    botoneras: { botonera: Botonera; buttons: TagButton[]; detalle_defs: DetalleDef[] }[]
    projects: { project: Project; events: TagEvent[]; drawing_json: string | null }[]
  }

  let { onBack, onAnalyze }: { onBack: () => void; onAnalyze?: (proj: Project) => void } = $props()

  let projectList = $state<Project[]>([])
  let editingId = $state<string | null>(null)
  let editName = $state('')
  let editSeason = $state('')
  let editComments = $state('')
  let editHomeTeam = $state('')
  let editAwayTeam = $state('')
  let editMatchDate = $state('')
  let editResult = $state('')
  let editCompetition = $state('')
  let editMatchday = $state('')
  let editVideoPath = $state('')
  let editSource = $state<'file' | 'live'>('file')
  let editFolderId = $state('')
  let loading = $state(true)
  let exporting = $state(false)
  let exportMessage = $state('')
  let exportError = $state(false)

  let searchText = $state('')
  let filterSeason = $state('')
  let filterSource = $state<'' | 'file' | 'live'>('')
  let sortBy = $state<'date_desc' | 'date_asc' | 'name_asc' | 'name_desc'>('date_desc')

  // --- Carpetas ---
  let folders = $state<Folder[]>([])
  let activeFolderId = $state<string | null>(null) // null = Todos los proyectos, 'unfiled' = Sin carpeta
  let expandedFolders = $state<Set<string>>(new Set())
  let creatingInFolder = $state<string | null>(null) // null = no creando, '__root__' = raíz, si no id de carpeta
  let newFolderName = $state('')
  let renamingFolderId = $state<string | null>(null)
  let renamingFolderValue = $state('')
  let folderBusy = $state(false)

  let dragProjectId = $state<string | null>(null)
  let dragOverTarget = $state<string | 'unfiled' | null>(null)

  let seasons = $derived(
    [...new Set(projectList.map(p => p.season).filter((s): s is string => !!s))].sort((a, b) => a.localeCompare(b, 'es'))
  )

  let folderParents = $derived(new Map<string, string | null | undefined>(folders.map(f => [f.id, f.parent_id ?? null])))

  function childrenOf(parentId: string | null): Folder[] {
    return folders.filter(f => (f.parent_id ?? null) === parentId)
  }

  function folderById(id: string): Folder | undefined {
    return folders.find(f => f.id === id)
  }

  function folderPath(id: string): Folder[] {
    const path: Folder[] = []
    let cur: string | undefined = id
    const seen = new Set<string>()
    while (cur && !seen.has(cur)) {
      seen.add(cur)
      const f = folderById(cur)
      if (!f) break
      path.unshift(f)
      cur = f.parent_id ?? undefined
    }
    return path
  }

  function folderPathName(id: string): string {
    return folderPath(id).map(f => f.name).join(' › ')
  }

  function isInSubtree(folderId: string, p: Project): boolean {
    if (!p.folder_id) return false
    let cur: string | null | undefined = p.folder_id
    const seen = new Set<string>()
    while (cur && !seen.has(cur)) {
      seen.add(cur)
      if (cur === folderId) return true
      cur = folderParents.get(cur) ?? null
    }
    return false
  }

  // Carpeta indicada + todas sus descendientes (subárbol completo).
  function foldersInSubtree(folderId: string): Folder[] {
    return folders.filter(f => {
      let cur: string | null | undefined = f.id
      const seen = new Set<string>()
      while (cur && !seen.has(cur)) {
        seen.add(cur)
        if (cur === folderId) return true
        cur = folderParents.get(cur) ?? null
      }
      return false
    })
  }

  // Proyectos a exportar desde una carpeta: todos los del subárbol, sin aplicar
  // búsqueda ni filtros, para que la copia de seguridad sea completa.
  let projectsInActiveSubtree = $derived.by(() => {
    const id = activeFolderId
    if (!id || id === 'unfiled') return []
    return projectList.filter(p => isInSubtree(id, p))
  })

  function toggleExpanded(id: string) {
    const s = new Set(expandedFolders)
    if (s.has(id)) s.delete(id)
    else s.add(id)
    expandedFolders = s
  }

  function expand(id: string) {
    if (!expandedFolders.has(id)) expandedFolders = new Set([...expandedFolders, id])
  }

  let treeRows = $derived.by(() => {
    const rows: { folder: Folder; depth: number }[] = []
    const seen = new Set<string>()
    const visit = (parentId: string | null, depth: number) => {
      for (const f of childrenOf(parentId)) {
        if (seen.has(f.id)) continue
        seen.add(f.id)
        rows.push({ folder: f, depth })
        if (expandedFolders.has(f.id)) visit(f.id, depth + 1)
      }
    }
    visit(null, 0)
    return rows
  })

  let folderOptions = $derived.by(() => {
    const opts: { id: string; name: string; depth: number }[] = []
    const visit = (parentId: string | null, depth: number) => {
      for (const f of childrenOf(parentId)) {
        opts.push({ id: f.id, name: f.name, depth })
        visit(f.id, depth + 1)
      }
    }
    visit(null, 0)
    return opts
  })

  let unfiledCount = $derived(projectList.filter(p => !p.folder_id).length)

  function countInFolder(folderId: string): number {
    return projectList.filter(p => p.folder_id === folderId).length
  }

  let hasActiveFilters = $derived(!!(searchText.trim() || filterSeason || filterSource))

  function matchesQuery(p: Project, q: string): boolean {
    return (
      p.name.toLowerCase().includes(q) ||
      (p.season ?? '').toLowerCase().includes(q) ||
      (p.comments ?? '').toLowerCase().includes(q) ||
      (p.home_team ?? '').toLowerCase().includes(q) ||
      (p.away_team ?? '').toLowerCase().includes(q) ||
      (p.match_date ?? '').includes(q) ||
      (p.result ?? '').toLowerCase().includes(q) ||
      (p.competition ?? '').toLowerCase().includes(q) ||
      (p.matchday ?? '').toLowerCase().includes(q)
    )
  }

  function sortProjects(list: Project[]): Project[] {
    switch (sortBy) {
      case 'date_asc':
        return list.slice().sort((a, b) => a.created_at.localeCompare(b.created_at))
      case 'name_asc':
        return list.slice().sort((a, b) => a.name.localeCompare(b.name, 'es', { sensitivity: 'base' }))
      case 'name_desc':
        return list.slice().sort((a, b) => b.name.localeCompare(a.name, 'es', { sensitivity: 'base' }))
      default:
        return list.slice().sort((a, b) => b.created_at.localeCompare(a.created_at))
    }
  }

  function inScope(p: Project): boolean {
    if (activeFolderId === null) return true
    if (activeFolderId === 'unfiled') return !p.folder_id
    return isInSubtree(activeFolderId, p)
  }

  // Proyectos tras aplicar alcance de carpeta + búsqueda/filtros
  let scopedProjects = $derived.by(() => {
    const q = searchText.trim().toLowerCase()
    return projectList.filter(p => {
      if (!inScope(p)) return false
      if (filterSeason && p.season !== filterSeason) return false
      if (filterSource && p.source_type !== filterSource) return false
      if (q && !matchesQuery(p, q)) return false
      return true
    })
  })

  // En una carpeta concreta, proyectos directos (para la vista índice)
  let directProjects = $derived(
    activeFolderId && activeFolderId !== 'unfiled'
      ? sortProjects(projectList.filter(p => p.folder_id === activeFolderId))
      : []
  )
  let subfoldersHere = $derived(
    activeFolderId && activeFolderId !== 'unfiled' ? childrenOf(activeFolderId) : []
  )

  // Agrupado por carpeta (vista "Todos" o búsqueda dentro de una carpeta)
  let groups = $derived.by(() => {
    if (activeFolderId === 'unfiled') return []
    if (activeFolderId && !hasActiveFilters) return []
    const map = new Map<string, { label: string; projects: Project[]; folderId: string | null }>()
    for (const p of scopedProjects) {
      const fid = p.folder_id ?? null
      const key = fid ?? '__unfiled__'
      const entry = map.get(key)
      if (entry) {
        entry.projects.push(p)
      } else {
        map.set(key, { label: fid ? folderPathName(fid) : 'Sin carpeta', projects: [p], folderId: fid })
      }
    }
    const list = [...map.values()]
    list.sort((a, b) => {
      if ((a.folderId === null) !== (b.folderId === null)) return a.folderId === null ? 1 : -1
      return a.label.localeCompare(b.label, 'es', { sensitivity: 'base' })
    })
    for (const g of list) g.projects = sortProjects(g.projects)
    return list
  })

  let showingFolderIndex = $derived(!!activeFolderId && activeFolderId !== 'unfiled' && !hasActiveFilters)

  let flatScoped = $derived(sortProjects(scopedProjects))

  let breadcrumb = $derived(
    activeFolderId && activeFolderId !== 'unfiled' ? folderPath(activeFolderId) : []
  )

  function clearFilters() {
    searchText = ''
    filterSeason = ''
    filterSource = ''
    sortBy = 'date_desc'
  }

  onMount(async () => {
    await Promise.all([loadProjects(), loadFolders()])
    validateActiveFolder()
  })

  async function loadProjects() {
    loading = true
    try {
      projectList = await invoke<Project[]>('get_projects')
    } catch (e) {
      console.error('Failed to load projects:', e)
    }
    loading = false
  }

  async function loadFolders() {
    try {
      folders = await invoke<Folder[]>('get_folders')
    } catch (e) {
      console.error('Failed to load folders:', e)
    }
  }

  function validateActiveFolder() {
    if (activeFolderId && activeFolderId !== 'unfiled' && !folderById(activeFolderId)) {
      activeFolderId = null
    }
  }

  // --- CRUD carpetas ---
  function startCreateFolder(parentId: string | null) {
    creatingInFolder = parentId === null ? '__root__' : parentId
    newFolderName = ''
  }

  function cancelCreateFolder() {
    creatingInFolder = null
    newFolderName = ''
  }

  function resolveCreateTarget(): string | null {
    return creatingInFolder === '__root__' ? null : creatingInFolder
  }

  async function createFolder(target: string | null) {
    const name = newFolderName.trim()
    if (!name || folderBusy) return
    folderBusy = true
    try {
      await invoke('create_folder', { name, parentId: target ?? null })
      if (target) expand(target)
      await loadFolders()
      newFolderName = ''
      creatingInFolder = null
    } catch (e) {
      console.error('Failed to create folder:', e)
    }
    folderBusy = false
  }

  function startRenameFolder(id: string) {
    renamingFolderId = id
    renamingFolderValue = folderById(id)?.name ?? ''
  }

  function cancelRenameFolder() {
    renamingFolderId = null
    renamingFolderValue = ''
  }

  async function renameFolder(id: string) {
    const name = renamingFolderValue.trim()
    if (!name) return
    try {
      await invoke('rename_folder', { folderId: id, name })
      await loadFolders()
      renamingFolderId = null
      renamingFolderValue = ''
    } catch (e) {
      console.error('Failed to rename folder:', e)
    }
  }

  async function deleteFolderOp(id: string) {
    const f = folderById(id)
    if (!f) return
    if (!(await confirm(`¿Eliminar la carpeta "${f.name}" y todas sus subcarpetas?\nLos proyectos se conservarán y pasarán a "Sin carpeta".`))) return
    try {
      await invoke('delete_folder', { folderId: id })
      if (activeFolderId === id) activeFolderId = null
      await loadFolders()
      await loadProjects()
    } catch (e) {
      console.error('Failed to delete folder:', e)
    }
  }

  // --- Mover proyectos entre carpetas ---
  async function moveProjectTo(projectId: string | null, target: string | 'unfiled') {
    dragOverTarget = null
    if (!projectId) return
    const folderId = target === 'unfiled' ? null : target
    try {
      await invoke('set_project_folder', { projectId, folderId })
      await loadProjects()
    } catch (e) {
      console.error('Failed to move project:', e)
    }
  }

  function startEdit(proj: Project) {
    editingId = proj.id
    editName = proj.name
    editSeason = proj.season ?? ''
    editComments = proj.comments ?? ''
    editHomeTeam = proj.home_team ?? ''
    editAwayTeam = proj.away_team ?? ''
    editMatchDate = proj.match_date ?? ''
    editResult = proj.result ?? ''
    editCompetition = proj.competition ?? ''
    editMatchday = proj.matchday ?? ''
    editVideoPath = proj.video_path ?? ''
    editSource = proj.source_type ?? 'file'
    editFolderId = proj.folder_id ?? ''
  }

  function cancelEdit() {
    editingId = null
    editName = ''
    editSeason = ''
    editComments = ''
    editHomeTeam = ''
    editAwayTeam = ''
    editMatchDate = ''
    editResult = ''
    editCompetition = ''
    editMatchday = ''
    editVideoPath = ''
    editSource = 'file'
    editFolderId = ''
  }

  async function saveEdit(proj: Project) {
    if (!editName.trim()) return
    const updated: Project = {
      ...proj,
      name: editName.trim(),
      video_path: editSource === 'live' ? '' : editVideoPath,
      season: editSeason.trim() || undefined,
      comments: editComments.trim() || undefined,
      home_team: editHomeTeam.trim() || undefined,
      away_team: editAwayTeam.trim() || undefined,
      match_date: editMatchDate || undefined,
      result: editResult.trim() || undefined,
      competition: editCompetition.trim() || undefined,
      matchday: editMatchday.trim() || undefined,
      source_type: editSource,
      folder_id: editFolderId || undefined,
    }
    try {
      await invoke('update_project', { project: updated })
      await loadProjects()
      editingId = null
    } catch (e) {
      console.error('Failed to update project:', e)
    }
  }

  async function deleteProj(proj: Project) {
    if (!(await confirm(`¿Eliminar proyecto "${proj.name}" y todos sus datos?`))) return
    try {
      await invoke('delete_project', { projectId: proj.id })
      await loadProjects()
    } catch (e) {
      console.error('Failed to delete project:', e)
    }
  }

  async function exportProject(proj: Project) {
    if (!get(hasFullAccess)) return
    try {
      const path = await save({
        defaultPath: `${proj.name}.json`,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      })
      if (!path) return

      const events = await invoke<TagEvent[]>('get_events', { projectId: proj.id })
      const bList = await invoke<Botonera[]>('get_botoneras')
      const botId = bList.length > 0 ? bList[0].id : ''
      const buttons = botId ? await invoke<TagButton[]>('get_buttons', { botoneraId: botId }) : []
      const payload = JSON.stringify({ project: proj, events, buttons }, null, 2)
      await invoke('write_export_file', { path, content: payload })
    } catch (e) {
      console.error('Export failed:', e)
    }
  }

  function sanitizeFileName(name: string): string {
    return name.replace(/[<>:"/\\|?*\u0000-\u001F]/g, '_').trim() || 'carpeta'
  }

  /**
   * Copia de seguridad de varios proyectos en un único fichero JSON.
   * Solo lectura: no se invoca ningún comando que modifique la base de datos,
   * los vídeos ni la licencia. El único destino es el archivo elegido por el usuario.
   */
  async function writeProjectsBackup(
    projects: Project[],
    foldersToInclude: Folder[],
    scope: ProjectsBackup['scope'],
    defaultFileName: string
  ) {
    if (!get(hasFullAccess) || exporting) return
    exporting = true
    exportMessage = ''
    exportError = false
    try {
      const path = await save({
        defaultPath: defaultFileName,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      })
      if (!path) return

      // Se conservan las botoneras usadas por estos proyectos (configuración
      // necesaria para restaurar los botones y las definiciones de detalle).
      const allBotoneras = await invoke<Botonera[]>('get_botoneras')
      const usedIds = new Set(projects.map(p => p.botonera_id).filter((id): id is string => !!id))
      const botoneras = usedIds.size > 0 ? allBotoneras.filter(b => usedIds.has(b.id)) : allBotoneras

      const botoneraEntries: ProjectsBackup['botoneras'] = []
      for (const botonera of botoneras) {
        const [buttons, detalleDefs] = await Promise.all([
          invoke<TagButton[]>('get_buttons', { botoneraId: botonera.id }),
          invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: botonera.id }),
        ])
        botoneraEntries.push({ botonera, buttons, detalle_defs: detalleDefs })
      }

      const projectEntries: ProjectsBackup['projects'] = []
      for (const project of projects) {
        const [events, drawingJson] = await Promise.all([
          invoke<TagEvent[]>('get_events', { projectId: project.id }),
          invoke<string | null>('get_drawing', { projectId: project.id }),
        ])
        projectEntries.push({ project, events, drawing_json: drawingJson })
      }

      const backup: ProjectsBackup = {
        format: 'scua-projects-backup',
        version: 1,
        exported_at: new Date().toISOString(),
        scope,
        folders: foldersToInclude,
        botoneras: botoneraEntries,
        projects: projectEntries,
      }
      await invoke('write_export_file', { path, content: JSON.stringify(backup, null, 2) })

      const target = scope.type === 'all' ? 'todos los proyectos' : `la carpeta "${scope.folder_path}"`
      exportMessage = `Copia de seguridad de ${target} guardada (${projects.length} proyecto${projects.length === 1 ? '' : 's'}).`
    } catch (e) {
      console.error('Bulk export failed:', e)
      exportError = true
      exportMessage = `No se pudo completar la exportación: ${String(e)}`
    } finally {
      exporting = false
    }
  }

  // Copia de seguridad de TODOS los proyectos, incluida la jerarquía de carpetas.
  async function exportAllProjects() {
    await writeProjectsBackup(projectList, folders, { type: 'all' }, 'SCUA_respaldo_proyectos.json')
  }

  // Copia de seguridad de una carpeta concreta y todas sus subcarpetas.
  async function exportFolder(folderId: string) {
    const folder = folderById(folderId)
    if (!folder) return
    await writeProjectsBackup(
      projectList.filter(p => isInSubtree(folderId, p)),
      foldersInSubtree(folderId),
      { type: 'folder', folder_id: folderId, folder_path: folderPathName(folderId) },
      `SCUA_${sanitizeFileName(folder.name)}.json`
    )
  }

  async function exportActiveFolder() {
    if (!activeFolderId || activeFolderId === 'unfiled') return
    await exportFolder(activeFolderId)
  }

  async function importProject() {
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: 'JSON', extensions: ['json'] }],
      })
      if (!path) return

      const content = await readTextFile(path as string)
      const data = JSON.parse(content)
      if (!data.project || !data.events) return

      const existing = await invoke<Project[]>('get_projects')
      if (existing.some(p => p.name === data.project.name)) {
        if (!(await confirm(`Ya existe un proyecto llamado "${data.project.name}". ¿Importar de todas formas?`))) return
      }

      data.project.id = crypto.randomUUID()
      data.project.folder_id = activeFolderId && activeFolderId !== 'unfiled' ? activeFolderId : undefined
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

  let showLiveImport = $state(false)
  let showCreate = $state(false)
  let creating = $state(false)
  let newName = $state('')
  let newSeason = $state('')
  let newComments = $state('')
  let newHomeTeam = $state('')
  let newAwayTeam = $state('')
  let newMatchDate = $state('')
  let newResult = $state('')
  let newCompetition = $state('')
  let newMatchday = $state('')
  let newVideoPath = $state('')
  let newSource = $state<'file' | 'live'>('file')
  let newFolderId = $state('')

  function openCreate() {
    newName = ''
    newSeason = ''
    newComments = ''
    newHomeTeam = ''
    newAwayTeam = ''
    newMatchDate = ''
    newResult = ''
    newCompetition = ''
    newMatchday = ''
    newVideoPath = ''
    newSource = 'file'
    newFolderId = activeFolderId && activeFolderId !== 'unfiled' ? activeFolderId : ''
    showCreate = true
  }

  function cancelCreate() {
    showCreate = false
  }

  async function browseNewVideo() {
    try {
      const file = await open({
        multiple: false,
        filters: [{ name: 'Vídeo', extensions: ['mp4', 'mkv', 'avi', 'mov', 'webm', 'ts', 'm2ts'] }],
      })
      if (file) newVideoPath = file as string
    } catch (e) {
      console.error('Failed to pick video:', e)
    }
  }

  async function browseEditVideo() {
    try {
      const file = await open({
        multiple: false,
        filters: [{ name: 'Vídeo', extensions: ['mp4', 'mkv', 'avi', 'mov', 'webm', 'ts', 'm2ts'] }],
      })
      if (file) editVideoPath = file as string
    } catch (e) {
      console.error('Failed to pick video:', e)
    }
  }

  async function createProject() {
    if (!newName.trim() || creating) return
    creating = true
    try {
      const project: Project = {
        id: crypto.randomUUID(),
        name: newName.trim(),
        video_path: newSource === 'live' ? '' : newVideoPath,
        created_at: new Date().toISOString(),
        season: newSeason.trim() || undefined,
        comments: newComments.trim() || undefined,
        home_team: newHomeTeam.trim() || undefined,
        away_team: newAwayTeam.trim() || undefined,
        match_date: newMatchDate || undefined,
        result: newResult.trim() || undefined,
        competition: newCompetition.trim() || undefined,
        matchday: newMatchday.trim() || undefined,
        source_type: newSource,
        folder_id: newFolderId || undefined,
      }
      await invoke('create_project', { project })
      showCreate = false
      await loadProjects()
    } catch (e) {
      console.error('Failed to create project:', e)
    }
    creating = false
  }

  function formatDate(iso: string): string {
    try {
      return new Date(iso).toLocaleDateString('es-ES', {
        year: 'numeric', month: 'short', day: 'numeric', hour: '2-digit', minute: '2-digit'
      })
    } catch {
      return iso
    }
  }
</script>

<div class="flex-1 w-full min-h-0 bg-surface text-content flex flex-col 
select-none">
  {#snippet ProjectRow(proj: Project)}
    {#if editingId === proj.id}
      <tr class="border-b border-border-light/50 bg-surface-video/20">
        <td colspan="6" class="py-3 px-1">
          <div class="space-y-2">
            <div>
              <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="ep-name">Nombre *</label>
              <input
                id="ep-name"
                type="text"
                bind:value={editName}
                class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm focus:border-primary outline-none"
                onkeydown={(e) => { if (e.key === 'Enter') saveEdit(proj); if (e.key === 'Escape') cancelEdit() }}
              />
            </div>

            <div>
              <span class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1">Tipo de proyecto</span>
              <div class="flex gap-1 p-1 bg-surface-raised rounded-lg">
                <button
                  type="button"
                  onclick={() => { editSource = 'file' }}
                  class="flex-1 px-3 py-1.5 rounded-md text-sm font-medium transition-colors"
                  class:bg-primary={editSource === 'file'}
                  class:text-content-inverse={editSource === 'file'}
                  class:hover:bg-surface-hover={editSource !== 'file'}
                >Desde fichero</button>
                <button
                  type="button"
                  onclick={() => { editSource = 'live' }}
                  class="flex-1 px-3 py-1.5 rounded-md text-sm font-medium transition-colors"
                  class:bg-primary={editSource === 'live'}
                  class:text-content-inverse={editSource === 'live'}
                  class:hover:bg-surface-hover={editSource !== 'live'}
                >En directo</button>
              </div>
            </div>

            <div>
              <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="ep-folder">Carpeta</label>
              <select
                id="ep-folder"
                bind:value={editFolderId}
                class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm"
              >
                <option value="">Sin carpeta</option>
                {#each folderOptions as o (o.id)}
                  <option value={o.id}>{'\u00A0\u00A0'.repeat(o.depth)}{o.name}</option>
                {/each}
              </select>
            </div>

            <div class="grid grid-cols-2 gap-3">
              <div>
                <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="ep-home">Equipo local</label>
                <input
                  id="ep-home"
                  type="text"
                  bind:value={editHomeTeam}
                  class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm"
                  placeholder="Opcional"
                />
              </div>
              <div>
                <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="ep-away">Equipo visitante</label>
                <input
                  id="ep-away"
                  type="text"
                  bind:value={editAwayTeam}
                  class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm"
                  placeholder="Opcional"
                />
              </div>
            </div>

            <div class="grid grid-cols-2 gap-3">
              <div>
                <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="ep-date">Fecha del partido</label>
                <input
                  id="ep-date"
                  type="date"
                  bind:value={editMatchDate}
                  class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm [color-scheme:dark]"
                />
              </div>
              <div>
                <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="ep-result">Resultado</label>
                <input
                  id="ep-result"
                  type="text"
                  bind:value={editResult}
                  class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm"
                  placeholder="Ej.: 2-1"
                />
              </div>
            </div>

            <div class="grid grid-cols-2 gap-3">
              <div>
                <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="ep-comp">Competición</label>
                <input
                  id="ep-comp"
                  type="text"
                  bind:value={editCompetition}
                  class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm"
                  placeholder="Opcional"
                />
              </div>
              <div>
                <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="ep-matchday">Jornada</label>
                <input
                  id="ep-matchday"
                  type="text"
                  bind:value={editMatchday}
                  class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm"
                  placeholder="Ej.: J12"
                />
              </div>
            </div>

            <div>
              <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="ep-season">Temporada</label>
              <input
                id="ep-season"
                type="text"
                bind:value={editSeason}
                placeholder="Ej.: 2025/26"
                class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm"
              />
            </div>

            <div>
              <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="ep-comments">Comentarios</label>
              <textarea
                id="ep-comments"
                bind:value={editComments}
                placeholder="Opcional"
                rows="2"
                class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm resize-none"
              ></textarea>
            </div>

            {#if editSource === 'file'}
              <div>
                <span class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1">Vídeo</span>
                <div class="flex items-center gap-2">
                  <button
                    type="button"
                    onclick={browseEditVideo}
                    class="px-3 py-1.5 bg-surface-raised hover:bg-surface-hover text-content text-sm rounded-lg transition-colors whitespace-nowrap"
                  >
                    Examinar...
                  </button>
                  <span class="text-xs text-content-muted truncate flex-1 min-w-0" title={editVideoPath}>
                    {editVideoPath || 'Sin vídeo (podrás etiquetar más adelante desde el análisis)'}
                  </span>
                </div>
              </div>
            {:else}
              <div class="bg-yellow-500/10 border border-yellow-500/30 rounded-lg px-3 py-2">
                <p class="text-xs text-yellow-600">El proyecto funciona en modo directo. La cámara y configuración de captura se seleccionarán al abrir el proyecto desde Análisis.</p>
              </div>
            {/if}

            <div class="flex items-center gap-2 pt-1">
              <span class="text-xs text-blue-400 mr-auto">Editando...</span>
              <button
                type="button"
                onclick={() => saveEdit(proj)}
                disabled={!editName.trim()}
                class="px-2 py-1.5 bg-primary hover:bg-primary-hover disabled:bg-surface-raised disabled:text-content-dim text-content-inverse text-xs rounded-lg transition-colors"
              >
                Guardar
              </button>
              <button
                type="button"
                onclick={cancelEdit}
                class="px-2 py-1.5 bg-surface-raised hover:bg-surface-hover text-content text-xs rounded-lg transition-colors"
              >
                Cancelar
              </button>
            </div>
          </div>
        </td>
      </tr>
    {:else}
      <tr
        class="border-b border-border-light/50 hover:bg-surface-raised/50 transition-colors group"
        draggable={true}
        ondragstart={(e) => { dragProjectId = proj.id; e.dataTransfer!.setData('text/plain', proj.id); e.dataTransfer!.effectAllowed = 'move' }}
        ondragend={() => dragProjectId = null}
        title="Arrastra la fila hasta una carpeta del panel izquierdo para mover el proyecto"
      >
        <td class="py-2 pr-3 min-w-0">
          <div class="flex items-center gap-2">
            <svg class="w-3.5 h-3.5 text-content-dim cursor-grab flex-shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
              <path stroke-linecap="round" stroke-linejoin="round" d="M6.75 12a.75.75 0 1 1-1.5 0 .75.75 0 0 1 1.5 0ZM12.75 12a.75.75 0 1 1-1.5 0 .75.75 0 0 1 1.5 0ZM18.75 12a.75.75 0 1 1-1.5 0 .75.75 0 0 1 1.5 0Z" />
            </svg>
            <div class="min-w-0">
              <p class="font-medium text-content truncate max-w-[260px]" title={proj.name}>{proj.name}</p>
              {#if proj.comments}
                <p class="text-xs text-content-dim italic truncate max-w-[260px] mt-0.5" title={proj.comments}>"{proj.comments}"</p>
              {/if}
              <p class="text-[11px] text-content-muted/70 truncate max-w-[260px] mt-0.5" title={proj.video_path}>{proj.video_path}</p>
            </div>
          </div>
        </td>
        <td class="py-2 px-3 text-content-secondary">{proj.season ?? '—'}</td>
        <td class="py-2 px-3 text-content-muted whitespace-nowrap">{formatDate(proj.created_at)}</td>
        <td class="py-2 px-3">
          {#if proj.source_type === 'live'}
            <span class="px-1.5 py-0.5 rounded text-[10px] font-bold tracking-wide bg-red-600/20 text-red-400 border border-red-600/40">DIRECTO</span>
          {:else}
            <span class="px-1.5 py-0.5 rounded text-[10px] font-bold tracking-wide bg-surface-raised text-content-dim border border-border">FICHERO</span>
          {/if}
        </td>
        <td class="py-2 px-3">
          <select
            value={proj.folder_id ?? ''}
            onchange={(e) => {
              const val = (e.target as HTMLSelectElement).value
              moveProjectTo(proj.id, val === '' ? 'unfiled' : val)
            }}
            class="w-full max-w-36 bg-surface-raised text-content rounded-lg px-2 py-1 border border-border text-xs outline-none focus:border-primary"
            title="Cambiar carpeta"
          >
            <option value="">Sin carpeta</option>
            {#each folderOptions as o (o.id)}
              <option value={o.id}>{'\u00A0\u00A0'.repeat(o.depth)}{o.name}</option>
            {/each}
          </select>
        </td>
        <td class="py-2 pl-3">
          <div class="flex items-center justify-end gap-1">
            <button
              type="button"
              onclick={() => onAnalyze?.(proj)}
              class="px-2.5 py-1.5 bg-green-600 hover:bg-green-500 text-content-inverse text-xs rounded-lg transition-colors whitespace-nowrap"
              title="Abrir este proyecto en el análisis"
            >
              ▶ Analizar
            </button>
            <button
              type="button"
              onclick={() => startEdit(proj)}
              class="p-2 text-content-dim hover:text-content hover:bg-surface-raised rounded-lg transition-colors"
              title="Editar"
            >
              <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                <path stroke-linecap="round" stroke-linejoin="round" d="m16.862 4.487 1.687-1.688a1.875 1.875 0 1 1 2.652 2.652L10.582 16.07a4.5 4.5 0 0 1-1.897 1.13L6 18l.8-2.685a4.5 4.5 0 0 1 1.13-1.897l8.932-8.931Zm0 0L19.5 7.125" />
              </svg>
            </button>
            <button
              type="button"
              onclick={() => exportProject(proj)}
              disabled={!$hasFullAccess}
              class="p-2 text-content-dim hover:text-content hover:bg-surface-raised disabled:opacity-40 disabled:cursor-not-allowed rounded-lg transition-colors"
              title={!$hasFullAccess ? 'Activa una licencia para exportar' : 'Exportar'}
            >
              <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                <path stroke-linecap="round" stroke-linejoin="round" d="M3 16.5v2.25A2.25 2.25 0 0 0 5.25 21h13.5A2.25 2.25 0 0 0 21 18.75V16.5M16.5 12 12 16.5m0 0L7.5 12m4.5 4.5V3" />
              </svg>
            </button>
            <button
              type="button"
              onclick={() => deleteProj(proj)}
              class="p-2 text-red-400 hover:text-red-300 hover:bg-red-900/30 rounded-lg transition-colors"
              title="Eliminar"
            >
              <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                <path stroke-linecap="round" stroke-linejoin="round" d="m14.74 9-.346 9m-4.788 0L9.26 9m9.968-3.21c.342.052.682.107 1.022.166m-1.022-.165L18.16 19.673a2.25 2.25 0 0 1-2.244 2.077H8.084a2.25 2.25 0 0 1-2.244-2.077L4.772 5.79m14.456 0a48.108 48.108 0 0 0-3.478-.397m-12 .562c.34-.059.68-.114 1.022-.165m0 0a48.11 48.11 0 0 1 3.478-.397m7.5 0v-.916c0-1.18-.91-2.164-2.09-2.201a51.964 51.964 0 0 0-3.32 0c-1.18.037-2.09 1.022-2.09 2.201v.916m7.5 0a48.667 48.667 0 0 0-7.5 0" />
              </svg>
            </button>
          </div>
        </td>
      </tr>
    {/if}
  {/snippet}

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
        <span class="text-content-dim font-normal text-base ml-2">/ Proyectos</span>
      </h1>
    </div>
    <div class="flex items-center gap-2">
      <button
        type="button"
        onclick={openCreate}
        class="px-3 py-1.5 bg-primary hover:bg-primary-hover text-content-inverse text-sm rounded-lg transition-colors"
      >
        + Nuevo proyecto
      </button>
      <button
        type="button"
        onclick={() => showLiveImport = true}
        class="px-3 py-1.5 bg-indigo-600 hover:bg-indigo-500 text-content-inverse text-sm rounded-lg transition-colors"
        title="Importar log de la app móvil y sincronizar con 2 anclas"
      >
        Importar log móvil
      </button>
      <button
        type="button"
        onclick={importProject}
        class="px-3 py-1.5 bg-green-600 hover:bg-green-500 text-content-inverse text-sm rounded-lg transition-colors"
      >
        Importar
      </button>
      <div class="w-px h-6 bg-border-light mx-1"></div>
      <button
        type="button"
        onclick={exportAllProjects}
        disabled={!$hasFullAccess || exporting || loading || projectList.length === 0}
        class="px-3 py-1.5 bg-blue-600 hover:bg-blue-500 disabled:opacity-40 disabled:cursor-not-allowed text-content-inverse text-sm rounded-lg transition-colors whitespace-nowrap"
        title={!$hasFullAccess ? 'Activa una licencia para exportar' : 'Guardar todos los proyectos en un único fichero (copia de seguridad)'}
      >
        {exporting ? 'Exportando...' : 'Exportar todo'}
      </button>
      {#if activeFolderId && activeFolderId !== 'unfiled'}
        <button
          type="button"
          onclick={exportActiveFolder}
          disabled={!$hasFullAccess || exporting || loading || projectsInActiveSubtree.length === 0}
          class="px-3 py-1.5 bg-indigo-600 hover:bg-indigo-500 disabled:opacity-40 disabled:cursor-not-allowed text-content-inverse text-sm rounded-lg transition-colors whitespace-nowrap"
          title="Exportar los proyectos de esta carpeta y todas sus subcarpetas"
        >
          Exportar carpeta ({projectsInActiveSubtree.length})
        </button>
      {/if}
    </div>
  </header>

  {#if exportMessage}
    {#if exportError}
      <div class="px-4 py-2 text-sm flex-shrink-0 border-b bg-red-900/30 text-red-300 border-red-800/50 flex items-center gap-3" role="status">
        <span>{exportMessage}</span>
        <button type="button" onclick={() => exportMessage = ''} class="ml-auto opacity-70 hover:opacity-100" title="Cerrar">✕</button>
      </div>
    {:else}
      <div class="px-4 py-2 text-sm flex-shrink-0 border-b bg-green-900/30 text-green-300 border-green-800/50 flex items-center gap-3" role="status">
        <span>{exportMessage}</span>
        <button type="button" onclick={() => exportMessage = ''} class="ml-auto opacity-70 hover:opacity-100" title="Cerrar">✕</button>
      </div>
    {/if}
  {/if}

  <div class="flex flex-1 min-h-0">
    <!-- Sidebar: árbol de carpetas -->
    <aside class="w-64 flex-shrink-0 border-r border-border-light bg-surface/50 flex flex-col min-h-0">
      <div class="px-3 py-2 border-b border-border-light/60 flex items-center justify-between flex-shrink-0">
        <span class="text-xs font-bold uppercase tracking-wider text-content-dim">Carpetas</span>
        <button
          type="button"
          onclick={() => startCreateFolder(null)}
          class="w-6 h-6 flex items-center justify-center rounded text-content-dim hover:text-content hover:bg-surface-raised transition-colors"
          title="Nueva carpeta"
        >＋</button>
      </div>
      <div class="flex-1 overflow-y-auto px-2 py-2 space-y-0.5">
        <button
          type="button"
          onclick={() => activeFolderId = null}
          class:bg-primary={activeFolderId === null}
          class:text-content-inverse={activeFolderId === null}
          class="w-full flex items-center gap-2 px-2 py-1.5 rounded-lg text-sm transition-colors hover:bg-surface-raised"
        >
          <svg class="w-4 h-4 flex-shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M3.75 6A2.25 2.25 0 0 1 6 3.75h2.25A2.25 2.25 0 0 1 10.5 6v2.25a2.25 2.25 0 0 1-2.25 2.25H6a2.25 2.25 0 0 1-2.25-2.25V6ZM3.75 15.75A2.25 2.25 0 0 1 6 13.5h2.25a2.25 2.25 0 0 1 2.25 2.25V18a2.25 2.25 0 0 1-2.25 2.25H6A2.25 2.25 0 0 1 3.75 18v-2.25ZM13.5 6a2.25 2.25 0 0 1 2.25-2.25H18A2.25 2.25 0 0 1 20.25 6v2.25A2.25 2.25 0 0 1 18 10.5h-2.25a2.25 2.25 0 0 1-2.25-2.25V6ZM13.5 15.75a2.25 2.25 0 0 1 2.25-2.25H18a2.25 2.25 0 0 1 2.25 2.25V18A2.25 2.25 0 0 1 18 20.25h-2.25A2.25 2.25 0 0 1 13.5 18v-2.25Z" />
          </svg>
          <span class="flex-1 text-left truncate" title="Todos los proyectos">Todos los proyectos</span>
          <span class="text-[11px] opacity-70">{projectList.length}</span>
        </button>

        <button
          type="button"
          onclick={() => activeFolderId = 'unfiled'}
          class:bg-primary={activeFolderId === 'unfiled'}
          class:text-content-inverse={activeFolderId === 'unfiled'}
          class="w-full flex items-center gap-2 px-2 py-1.5 rounded-lg text-sm transition-colors hover:bg-surface-raised"
          class:ring-2={dragOverTarget === 'unfiled'}
          class:ring-primary={dragOverTarget === 'unfiled'}
          ondragover={(e) => { e.preventDefault(); dragOverTarget = 'unfiled' }}
          ondragleave={() => { if (dragOverTarget === 'unfiled') dragOverTarget = null }}
          ondrop={(e) => { e.preventDefault(); moveProjectTo(dragProjectId, 'unfiled') }}
          title="Arrastra aquí un proyecto para dejar de asignarlo a una carpeta"
        >
          <svg class="w-4 h-4 flex-shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
            <path stroke-linecap="round" stroke-linejoin="round" d="M20.25 7.5l-.625 10.632a2.25 2.25 0 0 1-2.247 2.118H6.622a2.25 2.25 0 0 1-2.247-2.118L3.75 7.5m8.25 3v6.75m0 0-3-3m3 3 3-3M3.375 7.5h17.25c-.621 0-1.125-.504-1.125-1.125v-1.5c0-.621-.504-1.125-1.125-1.125H3.375c-.621 0-1.125.504-1.125 1.125v1.5c0 .621.504 1.125 1.125 1.125Z" />
          </svg>
          <span class="flex-1 text-left truncate">Sin carpeta</span>
          <span class="text-[11px] opacity-70">{unfiledCount}</span>
        </button>

        <div class="h-px bg-border-light/60 my-1"></div>

        {#each treeRows as { folder, depth } (folder.id)}
          {#if renamingFolderId === folder.id}
            <div class="flex items-center gap-1 px-2 py-1" style={`margin-left: ${8 + depth * 16}px`}>
              <input
                type="text"
                bind:value={renamingFolderValue}
                placeholder="Nombre"
                class="flex-1 min-w-0 bg-surface-raised text-content rounded px-2 py-1 text-xs outline-none focus:border-primary border border-border"
                onkeydown={(e) => { if (e.key === 'Enter') renameFolder(folder.id); if (e.key === 'Escape') cancelRenameFolder() }}
                onfocus={(e) => (e.target as HTMLInputElement).select()}
              />
              <button type="button" onclick={() => renameFolder(folder.id)} class="px-1 py-1 text-green-400" title="Guardar">✓</button>
              <button type="button" onclick={cancelRenameFolder} class="px-1 py-1 text-content-dim" title="Cancelar">✕</button>
            </div>
          {:else}
            <div class="relative group">
              <div
                onclick={() => activeFolderId = folder.id}
                role="button"
                tabindex="0"
                class="w-full flex items-center gap-1 pr-20 py-1.5 rounded-lg text-sm transition-colors hover:bg-surface-raised cursor-pointer"
                class:text-content-inverse={activeFolderId === folder.id}
                class:bg-primary={activeFolderId === folder.id}
                class:ring-2={dragOverTarget === folder.id}
                class:ring-primary={dragOverTarget === folder.id}
                style={`padding-left: ${8 + depth * 16}px`}
                ondragover={(e) => { e.preventDefault(); dragOverTarget = folder.id }}
                ondragleave={() => { if (dragOverTarget === folder.id) dragOverTarget = null }}
                ondrop={(e) => { e.preventDefault(); moveProjectTo(dragProjectId, folder.id) }}
                onkeydown={(e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); activeFolderId = folder.id } }}
                title="Arrastra aquí un proyecto para moverlo a esta carpeta"
              >
                <button
                  type="button"
                  onclick={(e) => { e.stopPropagation(); toggleExpanded(folder.id) }}
                  class="w-4 h-4 flex-shrink-0 rounded text-content-dim hover:text-content flex items-center justify-center"
                  title={expandedFolders.has(folder.id) ? 'Contraer' : 'Expandir'}
                >
                  {#if childrenOf(folder.id).length > 0}
                    <svg class="w-3 h-3 transition-transform" class:rotate-90={expandedFolders.has(folder.id)} fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                      <path stroke-linecap="round" stroke-linejoin="round" d="m8.25 4.5 7.5 7.5-7.5 7.5" />
                    </svg>
                  {:else}
                    <span class="w-3"></span>
                  {/if}
                </button>
                <svg class="w-4 h-4 flex-shrink-0" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                  <path stroke-linecap="round" stroke-linejoin="round" d="M2.25 12.75V12A2.25 2.25 0 0 1 4.5 9.75h15A2.25 2.25 0 0 1 21.75 12v.75m-8.69-6.44-2.12-2.12a1.5 1.5 0 0 0-1.061-.44H4.5A2.25 2.25 0 0 0 2.25 6v12a2.25 2.25 0 0 0 2.25 2.25h15A2.25 2.25 0 0 0 21.75 18V9a2.25 2.25 0 0 0-2.25-2.25h-5.379a1.5 1.5 0 0 1-1.06-.44Z" />
                </svg>
                <span class="flex-1 text-left truncate" title={folder.name}>{folder.name}</span>
                <span class="text-[11px] opacity-70 flex-shrink-0">{countInFolder(folder.id)}</span>
              </div>
              <div class="absolute right-1.5 top-1/2 -translate-y-1/2 flex items-center gap-0.5 opacity-0 group-hover:opacity-100">
                <button
                  type="button"
                  onclick={(e) => { e.stopPropagation(); exportFolder(folder.id) }}
                  disabled={!$hasFullAccess || exporting}
                  class="w-5 h-5 flex items-center justify-center rounded text-blue-400 hover:text-blue-300 disabled:opacity-40 disabled:cursor-not-allowed bg-surface-hover"
                  title={!$hasFullAccess ? 'Activa una licencia para exportar' : 'Exportar esta carpeta y sus subcarpetas'}
                >⇩</button>
                <button
                  type="button"
                  onclick={(e) => { e.stopPropagation(); startCreateFolder(folder.id) }}
                  class="w-5 h-5 flex items-center justify-center rounded text-content-dim hover:text-content bg-surface-hover"
                  title="Nueva subcarpeta"
                >＋</button>
                <button
                  type="button"
                  onclick={(e) => { e.stopPropagation(); startRenameFolder(folder.id) }}
                  class="w-5 h-5 flex items-center justify-center rounded text-content-dim hover:text-content bg-surface-hover"
                  title="Renombrar"
                >✎</button>
                <button
                  type="button"
                  onclick={(e) => { e.stopPropagation(); deleteFolderOp(folder.id) }}
                  class="w-5 h-5 flex items-center justify-center rounded text-red-400 hover:text-red-300 bg-surface-hover"
                  title="Eliminar"
                >🗑</button>
              </div>
            </div>
          {/if}

          {#if creatingInFolder === folder.id}
            <div class="flex items-center gap-1 px-2 py-1" style={`margin-left: ${8 + (depth + 1) * 16}px`}>
              <input
                type="text"
                bind:value={newFolderName}
                placeholder="Nombre de la subcarpeta"
                class="flex-1 min-w-0 bg-surface-raised text-content rounded px-2 py-1 text-xs outline-none focus:border-primary border border-border"
                onkeydown={(e) => { if (e.key === 'Enter') createFolder(folder.id); if (e.key === 'Escape') cancelCreateFolder() }}
                onfocus={(e) => (e.target as HTMLInputElement).select()}
              />
              <button type="button" onclick={() => createFolder(folder.id)} class="px-1 py-1 text-green-400" title="Crear">✓</button>
              <button type="button" onclick={cancelCreateFolder} class="px-1 py-1 text-content-dim" title="Cancelar">✕</button>
            </div>
          {/if}
        {/each}

        {#if creatingInFolder === '__root__'}
          <div class="flex items-center gap-1 px-2 py-1">
            <input
              type="text"
              bind:value={newFolderName}
              placeholder="Nombre de la carpeta"
              class="flex-1 min-w-0 bg-surface-raised text-content rounded px-2 py-1 text-xs outline-none focus:border-primary border border-border"
              onkeydown={(e) => { if (e.key === 'Enter') createFolder(null); if (e.key === 'Escape') cancelCreateFolder() }}
              onfocus={(e) => (e.target as HTMLInputElement).select()}
            />
            <button type="button" onclick={() => createFolder(null)} class="px-1 py-1 text-green-400" title="Crear">✓</button>
            <button type="button" onclick={cancelCreateFolder} class="px-1 py-1 text-content-dim" title="Cancelar">✕</button>
          </div>
        {/if}

        <p class="text-[11px] text-content-muted px-2 pt-2 leading-snug">
          Arrastra un proyecto sobre una carpeta para ubicarlo.
        </p>
      </div>
    </aside>

    <!-- Contenido -->
    <div class="flex-1 overflow-auto p-6">
      {#if loading}
        <div class="flex items-center justify-center h-full text-content-muted">Cargando...</div>
      {:else if projectList.length === 0}
        <div class="flex flex-col items-center justify-center h-full text-content-muted">
          <svg class="w-16 h-16 mb-4 text-content-dim" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1">
            <path stroke-linecap="round" stroke-linejoin="round" d="M2.25 12.75V12A2.25 2.25 0 0 1 4.5 9.75h15A2.25 2.25 0 0 1 21.75 12v.75m-8.69-6.44-2.12-2.12a1.5 1.5 0 0 0-1.061-.44H4.5A2.25 2.25 0 0 0 2.25 6v12a2.25 2.25 0 0 0 2.25 2.25h15A2.25 2.25 0 0 0 21.75 18V9a2.25 2.25 0 0 0-2.25-2.25h-5.379a1.5 1.5 0 0 1-1.06-.44Z" />
          </svg>
          <p class="text-lg">No hay proyectos</p>
          <p class="text-sm mt-1">Crea un proyecto desde la pantalla de Análisis o pulsa "+ Nuevo proyecto"</p>
        </div>
      {:else}
        <div class="max-w-5xl mx-auto">
          <!-- Toolbar de búsqueda / filtros / orden -->
          <div class="sticky top-0 z-10 bg-surface/95 backdrop-blur-sm pb-3 mb-1 flex flex-wrap items-center gap-2">
            <div class="relative flex-1 min-w-56">
              <svg class="w-4 h-4 absolute left-3 top-1/2 -translate-y-1/2 text-content-dim pointer-events-none" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                <path stroke-linecap="round" stroke-linejoin="round" d="m21 21-5.197-5.197m0 0A7.5 7.5 0 1 0 5.196 5.196a7.5 7.5 0 0 0 10.607 10.607Z" />
              </svg>
              <input
                type="text"
                bind:value={searchText}
                placeholder="Buscar por nombre, equipos, competición o cualquier campo..."
                class="w-full bg-surface-raised text-content rounded-lg pl-9 pr-8 py-2 border border-border text-sm focus:border-primary outline-none"
              />
              {#if searchText}
                <button
                  type="button"
                  onclick={() => searchText = ''}
                  class="absolute right-2 top-1/2 -translate-y-1/2 w-5 h-5 flex items-center justify-center rounded text-content-dim hover:text-content hover:bg-surface-hover transition-colors"
                  title="Limpiar búsqueda"
                >✕</button>
              {/if}
            </div>
            <select bind:value={filterSeason} class="bg-surface-raised text-content rounded-lg px-2 py-2 border border-border text-sm max-w-40">
              <option value="">Temporada: Todas</option>
              {#each seasons as s (s)}
                <option value={s}>{s}</option>
              {/each}
            </select>
            <select bind:value={filterSource} class="bg-surface-raised text-content rounded-lg px-2 py-2 border border-border text-sm">
              <option value="">Tipo: Todos</option>
              <option value="file">Fichero</option>
              <option value="live">Directo</option>
            </select>
            <select bind:value={sortBy} class="bg-surface-raised text-content rounded-lg px-2 py-2 border border-border text-sm">
              <option value="date_desc">Fecha ↓ (recientes)</option>
              <option value="date_asc">Fecha ↑ (antiguos)</option>
              <option value="name_asc">Nombre A-Z</option>
              <option value="name_desc">Nombre Z-A</option>
            </select>
          </div>

          <!-- Breadcrumb -->
          <div class="flex items-center gap-1 text-sm mb-2 flex-wrap">
            <button
              type="button"
              onclick={() => activeFolderId = null}
              class="px-2 py-0.5 rounded hover:bg-surface-raised text-content-secondary transition-colors font-medium"
              class:text-primary={activeFolderId === null}
            >Todos</button>
            {#each breadcrumb as f (f.id)}
              <span class="text-content-muted">›</span>
              <button
                type="button"
                onclick={() => activeFolderId = f.id}
                class="px-2 py-0.5 rounded hover:bg-surface-raised transition-colors font-medium"
                class:text-primary={activeFolderId === f.id}
                class:text-content-secondary={activeFolderId !== f.id}
              >{f.name}</button>
            {/each}
            {#if activeFolderId === 'unfiled'}
              <span class="text-content-muted">›</span>
              <span class="px-2 py-0.5 text-primary font-medium">Sin carpeta</span>
            {/if}
          </div>

          <p class="text-xs text-content-dim mb-2 uppercase tracking-wider font-semibold">
            {scopedProjects.length} de {projectList.length} proyecto{projectList.length !== 1 ? 's' : ''}
          </p>

          {#if scopedProjects.length === 0}
            <div class="flex flex-col items-center justify-center py-16 text-content-muted">
              <p class="text-lg">Sin resultados</p>
              <p class="text-sm mt-1">Ningún proyecto coincide con la búsqueda o los filtros</p>
              <button
                type="button"
                onclick={clearFilters}
                class="mt-4 px-3 py-1.5 bg-surface-raised hover:bg-surface-hover text-content text-sm rounded-lg transition-colors"
              >
                Limpiar filtros
              </button>
            </div>
          {:else if showingFolderIndex}
            <!-- Vista índice: subcarpetas + proyectos directos -->
            {#if subfoldersHere.length > 0}
              <div class="flex items-center gap-2 mb-3 flex-wrap">
                {#each subfoldersHere as f (f.id)}
                  <button
                    type="button"
                    onclick={() => activeFolderId = f.id}
                    class="flex items-center gap-2 px-3 py-2 bg-surface-raised hover:bg-surface-hover rounded-xl border border-border text-sm transition-colors group"
                  >
                    <svg class="w-4 h-4 text-content-dim" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                      <path stroke-linecap="round" stroke-linejoin="round" d="M2.25 12.75V12A2.25 2.25 0 0 1 4.5 9.75h15A2.25 2.25 0 0 1 21.75 12v.75m-8.69-6.44-2.12-2.12a1.5 1.5 0 0 0-1.061-.44H4.5A2.25 2.25 0 0 0 2.25 6v12a2.25 2.25 0 0 0 2.25 2.25h15A2.25 2.25 0 0 0 21.75 18V9a2.25 2.25 0 0 0-2.25-2.25h-5.379a1.5 1.5 0 0 1-1.06-.44Z" />
                    </svg>
                    <span class="font-medium">{f.name}</span>
                    <span class="text-[11px] text-content-dim">{countInFolder(f.id)}</span>
                  </button>
                {/each}
              </div>
            {/if}

            {#if directProjects.length > 0}
              <table class="w-full text-sm">
                <thead>
                  <tr class="text-left text-xs text-content-dim uppercase tracking-wider border-b-2 border-border-light">
                    <th class="py-2 pr-3 font-semibold">Nombre</th>
                    <th class="py-2 px-3 font-semibold w-28">Temporada</th>
                    <th class="py-2 px-3 font-semibold w-44">Fecha</th>
                    <th class="py-2 px-3 font-semibold w-24">Tipo</th>
                    <th class="py-2 px-3 font-semibold w-40">Carpeta</th>
                    <th class="py-2 pl-3 font-semibold text-right w-48">Acciones</th>
                  </tr>
                </thead>
                <tbody>
                  {#each directProjects as proj (proj.id)}
                    {@render ProjectRow(proj)}
                  {/each}
                </tbody>
              </table>
            {:else}
              <div class="flex flex-col items-center justify-center py-16 text-content-muted">
                <p class="text-lg">Carpeta vacía</p>
                <p class="text-sm mt-1">Arrastra proyectos aquí o usa la columna "Carpeta" para moverlos</p>
              </div>
            {/if}
          {:else if activeFolderId === 'unfiled'}
            <!-- Sin carpeta: lista plana -->
            <div>
              <table class="w-full text-sm">
                <thead>
                  <tr class="text-left text-xs text-content-dim uppercase tracking-wider border-b-2 border-border-light">
                    <th class="py-2 pr-3 font-semibold">Nombre</th>
                    <th class="py-2 px-3 font-semibold w-28">Temporada</th>
                    <th class="py-2 px-3 font-semibold w-44">Fecha</th>
                    <th class="py-2 px-3 font-semibold w-24">Tipo</th>
                    <th class="py-2 pl-3 font-semibold text-right w-48">Acciones</th>
                  </tr>
                </thead>
                <tbody>
                  {#each flatScoped as proj (proj.id)}
                    {@render ProjectRow(proj)}
                  {/each}
                </tbody>
              </table>
            </div>
          {:else}
            <!-- Vista agrupada por carpeta -->
            {#each groups as group (group.folderId ?? '__unfiled__')}
              <div class="mb-4 last:mb-0">
                <div class="flex items-center gap-2 mb-1">
                  {#if group.folderId}
                    <button
                      type="button"
                      onclick={() => activeFolderId = group.folderId}
                      class="flex items-center gap-1.5 text-sm font-semibold text-content-secondary hover:text-content transition-colors"
                    >
                      <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M2.25 12.75V12A2.25 2.25 0 0 1 4.5 9.75h15A2.25 2.25 0 0 1 21.75 12v.75m-8.69-6.44-2.12-2.12a1.5 1.5 0 0 0-1.061-.44H4.5A2.25 2.25 0 0 0 2.25 6v12a2.25 2.25 0 0 0 2.25 2.25h15A2.25 2.25 0 0 0 21.75 18V9a2.25 2.25 0 0 0-2.25-2.25h-5.379a1.5 1.5 0 0 1-1.06-.44Z" />
                      </svg>
                      {group.label}
                    </button>
                  {:else}
                    <span class="flex items-center gap-1.5 text-sm font-semibold text-content-dim">
                      <svg class="w-4 h-4" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
                        <path stroke-linecap="round" stroke-linejoin="round" d="M20.25 7.5l-.625 10.632a2.25 2.25 0 0 1-2.247 2.118H6.622a2.25 2.25 0 0 1-2.247-2.118L3.75 7.5m8.25 3v6.75m0 0-3-3m3 3 3-3M3.375 7.5h17.25c-.621 0-1.125-.504-1.125-1.125v-1.5c0-.621-.504-1.125-1.125-1.125H3.375c-.621 0-1.125.504-1.125 1.125v1.5c0 .621.504 1.125 1.125 1.125Z" />
                      </svg>
                      {group.label}
                    </span>
                  {/if}
                  <span class="text-[11px] text-content-muted">({group.projects.length})</span>
                </div>
                <table class="w-full text-sm">
                  <thead>
                    <tr class="text-left text-xs text-content-dim uppercase tracking-wider border-b-2 border-border-light">
                      <th class="py-2 pr-3 font-semibold">Nombre</th>
                      <th class="py-2 px-3 font-semibold w-28">Temporada</th>
                      <th class="py-2 px-3 font-semibold w-44">Fecha</th>
                      <th class="py-2 px-3 font-semibold w-24">Tipo</th>
                      <th class="py-2 pl-3 font-semibold text-right w-48">Acciones</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each group.projects as proj (proj.id)}
                      {@render ProjectRow(proj)}
                    {/each}
                  </tbody>
                </table>
              </div>
            {/each}
          {/if}
        </div>
      {/if}
    </div>
  </div>
</div>

{#if showCreate}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) cancelCreate() }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[520px] max-h-[90vh] overflow-y-auto p-5" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="text-lg font-bold text-content mb-4">Nuevo proyecto</h2>
      <div class="space-y-3">
        <div>
          <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="np-name">Nombre *</label>
          <input
            id="np-name"
            type="text"
            bind:value={newName}
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm focus:border-primary outline-none"
            placeholder="Nombre del proyecto"
            onkeydown={(e) => { if (e.key === 'Enter') createProject(); if (e.key === 'Escape') cancelCreate() }}
          />
        </div>

        <div>
          <span class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1">Tipo de proyecto</span>
          <div class="flex gap-1 p-1 bg-surface-raised rounded-lg">
            <button
              type="button"
              onclick={() => { newSource = 'file' }}
              class="flex-1 px-3 py-1.5 rounded-md text-sm font-medium transition-colors"
              class:bg-primary={newSource === 'file'}
              class:text-content-inverse={newSource === 'file'}
              class:hover:bg-surface-hover={newSource !== 'file'}
            >Desde fichero</button>
            <button
              type="button"
              onclick={() => { newSource = 'live' }}
              class="flex-1 px-3 py-1.5 rounded-md text-sm font-medium transition-colors"
              class:bg-primary={newSource === 'live'}
              class:text-content-inverse={newSource === 'live'}
              class:hover:bg-surface-hover={newSource !== 'live'}
            >En directo</button>
          </div>
        </div>

        <div>
          <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="np-folder">Carpeta</label>
          <select
            id="np-folder"
            bind:value={newFolderId}
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
          >
            <option value="">Sin carpeta</option>
            {#each folderOptions as o (o.id)}
              <option value={o.id}>{'\u00A0\u00A0'.repeat(o.depth)}{o.name}</option>
            {/each}
          </select>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="np-home">Equipo local</label>
            <input
              id="np-home"
              type="text"
              bind:value={newHomeTeam}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
              placeholder="Opcional"
            />
          </div>
          <div>
            <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="np-away">Equipo visitante</label>
            <input
              id="np-away"
              type="text"
              bind:value={newAwayTeam}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
              placeholder="Opcional"
            />
          </div>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="np-date">Fecha del partido</label>
            <input
              id="np-date"
              type="date"
              bind:value={newMatchDate}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm [color-scheme:dark]"
            />
          </div>
          <div>
            <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="np-result">Resultado</label>
            <input
              id="np-result"
              type="text"
              bind:value={newResult}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
              placeholder="Ej.: 2-1"
            />
          </div>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="np-comp">Competición</label>
            <input
              id="np-comp"
              type="text"
              bind:value={newCompetition}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
              placeholder="Opcional"
            />
          </div>
          <div>
            <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="np-matchday">Jornada</label>
            <input
              id="np-matchday"
              type="text"
              bind:value={newMatchday}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
              placeholder="Ej.: J12"
            />
          </div>
        </div>

        <div>
          <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="np-season">Temporada</label>
          <input
            id="np-season"
            type="text"
            bind:value={newSeason}
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            placeholder="Ej.: 2025/26"
          />
        </div>

        <div>
          <label class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1" for="np-comments">Comentarios</label>
          <textarea
            id="np-comments"
            bind:value={newComments}
            rows="2"
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm resize-none"
            placeholder="Opcional"
          ></textarea>
        </div>

        {#if newSource === 'file'}
          <div>
            <span class="block text-xs font-semibold text-content-secondary uppercase tracking-wider mb-1">Vídeo</span>
            <div class="flex items-center gap-2">
              <button
                type="button"
                onclick={browseNewVideo}
                class="px-3 py-2 bg-surface-raised hover:bg-surface-hover text-content text-sm rounded-lg transition-colors whitespace-nowrap"
              >
                Examinar...
              </button>
              <span class="text-xs text-content-muted truncate flex-1 min-w-0" title={newVideoPath}>
                {newVideoPath || 'Sin vídeo (podrás etiquetar más adelante desde el análisis)'}
              </span>
            </div>
          </div>
        {:else}
          <div class="bg-yellow-500/10 border border-yellow-500/30 rounded-lg px-3 py-2">
            <p class="text-xs text-yellow-600">El proyecto se creará en modo directo. La cámara y configuración de captura se seleccionarán al abrir el proyecto desde Análisis.</p>
          </div>
        {/if}
      </div>

      <div class="flex gap-2 mt-5">
        <button
          type="button"
          onclick={createProject}
          disabled={!newName.trim() || creating}
          class="flex-1 py-2 bg-green-600 hover:bg-green-500 disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm transition-colors"
        >
          {creating ? 'Creando...' : newSource === 'live' ? 'Crear proyecto directo' : 'Crear proyecto'}
        </button>
        <button
          type="button"
          onclick={cancelCreate}
          class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors"
        >
          Cancelar
        </button>
      </div>
    </div>
  </div>
{/if}

{#if showLiveImport}
  <LiveLogImportModal
    projects={projectList}
    activeFolderId={activeFolderId ?? ''}
    onClose={() => showLiveImport = false}
    onImported={(proj) => { showLiveImport = false; onAnalyze?.(proj) }}
  />
{/if}