<script lang="ts">
  import { onMount } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { open, confirm, save } from '@tauri-apps/plugin-dialog'
  import { readTextFile } from '@tauri-apps/plugin-fs'
  import type { Project, TagEvent, TagButton, Botonera } from '../types'

  let { onBack }: { onBack: () => void } = $props()

  let projectList = $state<Project[]>([])
  let editingId = $state<string | null>(null)
  let editName = $state('')
  let editSeason = $state('')
  let editComments = $state('')
  let loading = $state(true)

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
      <div class="max-w-3xl mx-auto space-y-3">
        <h2 class="text-sm font-semibold text-content-dim uppercase tracking-wider mb-4">
          {projectList.length} proyecto{projectList.length !== 1 ? 's' : ''}
        </h2>
        {#each projectList as proj (proj.id)}
          <div class="bg-surface rounded-xl border border-border-light p-4 flex items-center justify-between gap-4">
            <div class="flex-1 min-w-0">
              {#if editingId === proj.id}
                <div class="space-y-2">
                  <input
                    type="text"
                    bind:value={editName}
                    class="w-full bg-surface-raised text-content rounded-lg px-3 py-1.5 border border-border text-sm flex-1"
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
              {:else}
                <p class="text-sm font-medium text-content truncate">{proj.name}</p>
                <p class="text-xs text-content-muted mt-0.5 truncate">{proj.video_path}</p>
                <p class="text-xs text-content-muted mt-0.5">{formatDate(proj.created_at)}</p>
                {#if proj.season}
                  <p class="text-xs text-content-dim mt-0.5">Temporada: {proj.season}</p>
                {/if}
                {#if proj.comments}
                  <p class="text-xs text-content-dim mt-0.5 italic">"{proj.comments}"</p>
                {/if}
              {/if}
            </div>
            <div class="flex items-center gap-1.5 flex-shrink-0">
              {#if editingId === proj.id}
                <span class="text-xs text-blue-400 px-2">Editando...</span>
              {:else}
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
                  class="p-2 text-content-dim hover:text-content hover:bg-surface-raised rounded-lg transition-colors"
                  title="Exportar"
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
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {/if}
  </div>
</div>
