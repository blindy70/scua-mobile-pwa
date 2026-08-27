<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { open, confirm, save } from '@tauri-apps/plugin-dialog'
  import { readTextFile } from '@tauri-apps/plugin-fs'
  import type { Project, TagEvent, TagButton, Botonera } from '../types'
  import { hasFullAccess } from '../stores/licenseStore'
  import { get } from 'svelte/store'

  let { onBack, onAnalyze }: { onBack: () => void; onAnalyze?: (proj: Project) => void } = $props()

  let projectList = $state<Project[]>([])
  let editingId = $state<string | null>(null)
  let editName = $state('')
  let editSeason = $state('')
  let editComments = $state('')
  let loading = $state(true)

  let searchText = $state('')
  let filterSeason = $state('')
  let filterSource = $state<'' | 'file' | 'live'>('')
  let sortBy = $state<'date_desc' | 'date_asc' | 'name_asc' | 'name_desc'>('date_desc')

  let seasons = $derived(
    [...new Set(projectList.map(p => p.season).filter((s): s is string => !!s))].sort((a, b) => a.localeCompare(b, 'es'))
  )

  let visibleProjects = $derived.by(() => {
    const q = searchText.trim().toLowerCase()
    const list = projectList.filter(p => {
      if (filterSeason && p.season !== filterSeason) return false
      if (filterSource && p.source_type !== filterSource) return false
      if (!q) return true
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
    })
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
  })

  function clearFilters() {
    searchText = ''
    filterSeason = ''
    filterSource = ''
    sortBy = 'date_desc'
  }

  onMount(async () => {
    await loadProjects()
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

  function startEdit(proj: Project) {
    editingId = proj.id
    editName = proj.name
    editSeason = proj.season ?? ''
    editComments = proj.comments ?? ''
  }

  function cancelEdit() {
    editingId = null
    editName = ''
    editSeason = ''
    editComments = ''
  }

  async function saveEdit(proj: Project) {
    if (!editName.trim()) return
    const updated: Project = {
      ...proj,
      name: editName.trim(),
      season: editSeason.trim() || undefined,
      comments: editComments.trim() || undefined,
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
        onclick={importProject}
        class="px-3 py-1.5 bg-green-600 hover:bg-green-500 text-content-inverse text-sm rounded-lg transition-colors"
      >
        Importar
      </button>
    </div>
  </header>

  <div class="flex-1 overflow-auto p-6">
    {#if loading}
      <div class="flex items-center justify-center h-full text-content-muted">Cargando...</div>
    {:else if projectList.length === 0}
      <div class="flex flex-col items-center justify-center h-full text-content-muted">
        <svg class="w-16 h-16 mb-4 text-content-dim" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="1">
          <path stroke-linecap="round" stroke-linejoin="round" d="M2.25 12.75V12A2.25 2.25 0 0 1 4.5 9.75h15A2.25 2.25 0 0 1 21.75 12v.75m-8.69-6.44-2.12-2.12a1.5 1.5 0 0 0-1.061-.44H4.5A2.25 2.25 0 0 0 2.25 6v12a2.25 2.25 0 0 0 2.25 2.25h15A2.25 2.25 0 0 0 21.75 18V9a2.25 2.25 0 0 0-2.25-2.25h-5.379a1.5 1.5 0 0 1-1.06-.44Z" />
        </svg>
        <p class="text-lg">No hay proyectos</p>
        <p class="text-sm mt-1">Crea un proyecto desde la pantalla de Análisis</p>
      </div>
    {:else}
      <div class="max-w-5xl mx-auto">
        <!-- Toolbar de búsqueda / filtros / orden -->
        <div class="sticky top-0 z-10 bg-surface/95 backdrop-blur-sm pb-3 mb-1 flex items-center gap-2 flex-wrap">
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

        <p class="text-xs text-content-dim mb-2 uppercase tracking-wider font-semibold">
          {visibleProjects.length} de {projectList.length} proyecto{projectList.length !== 1 ? 's' : ''}
        </p>

        {#if visibleProjects.length === 0}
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
        {:else}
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
              {#each visibleProjects as proj (proj.id)}
                {#if editingId === proj.id}
                  <tr class="border-b border-border-light/50 bg-surface-video/20">
                    <td colspan="5" class="py-3 px-1">
                      <div class="space-y-2">
                        <input
                          type="text"
                          bind:value={editName}
                          class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm"
                          onkeydown={(e) => { if (e.key === 'Enter') saveEdit(proj); if (e.key === 'Escape') cancelEdit() }}
                        />
                        <input
                          type="text"
                          bind:value={editSeason}
                          placeholder="Temporada"
                          class="w-full bg-surface-raised text-content-secondary rounded-lg px-3 py-1.5 border border-border text-sm"
                        />
                        <textarea
                          bind:value={editComments}
                          placeholder="Comentarios"
                          rows="2"
                          class="w-full bg-surface-raised text-content-secondary rounded-lg px-3 py-1.5 border border-border text-sm resize-none"
                        ></textarea>
                        <div class="flex items-center gap-2">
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
                  <tr class="border-b border-border-light/50 hover:bg-surface-raised/50 transition-colors group">
                    <td class="py-2 pr-3 min-w-0">
                      <p class="font-medium text-content truncate max-w-[320px]" title={proj.name}>{proj.name}</p>
                      {#if proj.comments}
                        <p class="text-xs text-content-dim italic truncate max-w-[320px] mt-0.5" title={proj.comments}>"{proj.comments}"</p>
                      {/if}
                      <p class="text-[11px] text-content-muted/70 truncate max-w-[320px] mt-0.5" title={proj.video_path}>{proj.video_path}</p>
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
                          title="Renombrar"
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
              {/each}
            </tbody>
          </table>
        {/if}
      </div>
    {/if}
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
