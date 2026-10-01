<script lang="ts">
  import { invoke } from '@tauri-apps/api/core'
  import { open } from '@tauri-apps/plugin-dialog'
  import { currentProject } from '../stores/projectStore'
  import { videoPath } from '../stores/videoStore'
  import { get } from 'svelte/store'
  import type { Project } from '../types'

  let { open: show, missingPath, onclose, onlinked }: {
    open: boolean
    missingPath: string
    onclose: () => void
    onlinked?: (path: string) => void
  } = $props()

  let linking = $state(false)

  async function locate() {
    if (!missingPath || linking) return
    linking = true
    try {
      const file = await open({
        multiple: false,
        title: 'Localizar el video del proyecto',
        filters: [{ name: 'Vídeo', extensions: ['mp4', 'mkv', 'avi', 'mov', 'webm', 'ts', 'm2ts'] }],
      })
      if (file) {
        const proj = get(currentProject)
        if (proj) {
          const updated: Project = { ...proj, video_path: file as string, source_type: 'file' }
          await invoke('update_project', { project: updated })
          currentProject.set(updated)
        }
        videoPath.set(file as string)
        onlinked?.(file as string)
        onclose()
      }
    } catch (e) {
      console.error('Failed to relink video:', e)
    } finally {
      linking = false
    }
  }
</script>

{#if show && missingPath}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-[60]" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) onclose() }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[480px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="text-lg font-semibold text-content mb-1">Video no encontrado</h2>
      <p class="text-xs text-content-muted mb-4">La ruta guardada no existe en disco. Localiza el nuevo archivo de video para no perder el análisis y poder exportar.</p>
      <p class="text-xs text-red-400 break-all bg-surface-raised rounded-lg px-3 py-2 mb-4" title={missingPath}>{missingPath}</p>
      <div class="flex gap-2">
        <button
          type="button"
          onclick={locate}
          disabled={linking}
          class="flex-1 py-2 bg-primary hover:bg-primary-hover disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm transition-colors"
        >
          {linking ? 'Buscando...' : 'Localizar...'}
        </button>
        <button
          type="button"
          onclick={onclose}
          class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors"
        >
          Cancelar
        </button>
      </div>
    </div>
  </div>
{/if}