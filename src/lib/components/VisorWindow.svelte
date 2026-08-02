<script lang="ts">
  import { onMount, onDestroy } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
  import VideoPlayer from './VideoPlayer.svelte'
  import DrawingOverlay from './DrawingOverlay.svelte'
  import { currentProject } from '../stores/projectStore'
  import { activeEventId, drawingOpen } from '../stores/uiStore'
  import { currentTime } from '../stores/videoStore'
  import { filteredEvents } from '../stores/eventStore'
  import { saveDrawing } from '../stores/persistence'
  import { startWindowMonitor, listenForAppQuit, emitReady, setupSyncInitListener } from '../stores/windowMonitor'
  import type { DrawingStroke } from '../types'

  const win = getCurrentWebviewWindow()

  let showDrawing = $state(false)
  let drawingStrokes = $state<DrawingStroke[]>([])

  let cleanups: (() => void)[] = []

  onMount(() => {
    emitReady()
    cleanups.push(startWindowMonitor('visor'))
    cleanups.push(listenForAppQuit())
    cleanups.push(setupSyncInitListener())
  })

  onDestroy(() => {
    for (const fn of cleanups) fn()
  })

  $effect(() => {
    if (!$activeEventId) {
      showDrawing = false
      drawingOpen.set(false)
    }
  })

  let drawingRequested = $state(false)
  $effect(() => {
    if ($drawingOpen) {
      if (!$activeEventId) return
      const proj = $currentProject
      if (!proj) return
      if (drawingRequested) return
      drawingRequested = true
      const projId = proj.id
      const aeId = $activeEventId
      ;(async () => {
        try {
          const json = await invoke<string | null>('get_drawing', { projectId: projId })
          drawingStrokes = json ? JSON.parse(json) : []
        } catch {
          drawingStrokes = []
        }
        if ($activeEventId === aeId && $drawingOpen) {
          const ev = $filteredEvents.find(e => e.id === aeId)
          if (ev && $currentTime >= ev.end_time - 0.05) {
            currentTime.set(ev.start_time)
          }
          showDrawing = true
        }
      })()
    } else {
      drawingRequested = false
      showDrawing = false
    }
  })

  async function toggleDrawing() {
    if (!$currentProject || !$activeEventId) return
    drawingOpen.set(!showDrawing)
  }

  async function handleDrawingSave(strokes: DrawingStroke[]) {
    if (!$currentProject) return
    drawingStrokes = strokes
    saveDrawing($currentProject.id, JSON.stringify(strokes))
    showDrawing = false
    drawingOpen.set(false)
  }

  function minimize() { win.minimize() }
  async function toggleMaximize() {
    await win.toggleMaximize()
    maximized = await win.isMaximized()
  }
  function closeWin() { win.close() }

  let maximized = $state(false)

  function startDrag(e: MouseEvent) {
    const target = e.target as HTMLElement
    if (target.closest('.control-btn')) return
    win.startDragging()
  }
</script>

<div class="h-screen w-screen bg-surface-video flex flex-col overflow-hidden">
    <div class="titlebar flex-shrink-0" onmousedown={startDrag} role="presentation">
    <div class="titlebar-drag">
      <span class="title-text">Visor</span>
      {#if $currentProject}
        <span class="title-separator">—</span>
        <span class="title-project">{$currentProject.name}</span>
      {/if}
    </div>
    <div class="window-controls">
      <button type="button" class="control-btn" onclick={() => { if ($activeEventId && $currentProject) toggleDrawing() }} title="Dibujo">
        <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path stroke-linecap="round" stroke-linejoin="round" d="M15.232 5.232l3.536 3.536m-2.036-5.036a2.5 2.5 0 113.536 3.536L6.5 21.036H3v-3.572L16.732 3.732z"/></svg>
      </button>
      <button type="button" class="control-btn" onclick={minimize} title="Minimizar">
        <svg width="12" height="12" viewBox="0 0 12 12"><rect x="1" y="5.5" width="10" height="1" fill="currentColor"/></svg>
      </button>
      <button type="button" class="control-btn" onclick={toggleMaximize} title={maximized ? 'Restaurar' : 'Maximizar'}>
        {#if maximized}
          <svg width="12" height="12" viewBox="0 0 12 12"><rect x="3" y="0.5" width="8" height="8" rx="0.5" fill="none" stroke="currentColor" stroke-width="1"/><rect x="0.5" y="3" width="8" height="8" rx="0.5" fill="var(--color-surface)" stroke="currentColor" stroke-width="1"/></svg>
        {:else}
          <svg width="12" height="12" viewBox="0 0 12 12"><rect x="1.5" y="1.5" width="9" height="9" rx="1" fill="none" stroke="currentColor" stroke-width="1"/></svg>
        {/if}
      </button>
      <button type="button" class="control-btn control-close" onclick={closeWin} title="Cerrar">
        <svg width="12" height="12" viewBox="0 0 12 12"><path d="M2 2l8 8M10 2l-8 8" stroke="currentColor" stroke-width="1.5" fill="none"/></svg>
      </button>
    </div>
  </div>
  <div class="flex-1 relative min-h-0">
    <VideoPlayer />
    {#if $currentProject && $activeEventId}
      <DrawingOverlay
        projectId={$currentProject.id}
        initialStrokes={drawingStrokes}
        enabled={showDrawing}
        onSave={handleDrawingSave}
        onClose={() => { showDrawing = false; drawingOpen.set(false) }}
      />
    {/if}
  </div>
</div>

<style>
  .titlebar {
    height: 28px;
    background: var(--color-surface);
    display: flex;
    align-items: center;
    padding: 0 4px 0 10px;
    user-select: none;
    flex-shrink: 0;
  }
  .titlebar-drag {
    flex: 1;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 6px;
    overflow: hidden;
  }
  .title-text {
    font-size: 12px;
    color: var(--color-content-secondary);
    letter-spacing: 0.3px;
    white-space: nowrap;
  }
  .title-separator {
    font-size: 12px;
    color: var(--color-content-muted);
  }
  .title-project {
    font-size: 12px;
    color: var(--color-content);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .window-controls {
    display: flex;
    align-items: center;
    height: 100%;
  }
  .control-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 36px;
    height: 100%;
    border: none;
    background: transparent;
    color: var(--color-content-dim);
    cursor: pointer;
    transition: background 0.15s, color 0.15s;
  }
  .control-btn:hover {
    background: var(--color-surface-hover);
    color: var(--color-content);
  }
  .control-close:hover {
    background: #e81123;
    color: white;
  }
</style>
