<script lang="ts">
  import { invoke } from '@tauri-apps/api/core'
  import { open } from '@tauri-apps/plugin-dialog'
  import { readTextFile } from '@tauri-apps/plugin-fs'
  import type { Botonera, DetalleDef, Project, TagButton, TagEvent } from '../types'
  import { addEvent } from '../stores/eventStore'
  import { flushQueue, saveEvent } from '../stores/persistence'
  import {
    formatOffset,
    makeId,
    mapLiveLogEvents,
    parseLiveLog,
    type Anchor,
    type LiveLogFile,
    type LiveLogMode,
  } from '../utils/liveLog'

  let {
    projects,
    activeFolderId = '',
    onClose,
    onImported,
  }: {
    projects: Project[]
    activeFolderId?: string
    onClose: () => void
    onImported?: (project: Project, count: number) => void
  } = $props()

  type Target = 'existing' | 'new'
  type Config = { mode?: LiveLogMode; label?: string; color?: string; pre_seconds: number; post_seconds: number }

  let target = $state<Target>('existing')
  let targetProjectId = $state('')
  let newProjectName = $state('')
  let newVideoPath = $state('')
  let log = $state<LiveLogFile | null>(null)
  let config = $state<Record<string, Config>>({})
  let configBotoneraId = $state('')
  let detalleNames = $state<Record<string, string>>({})
  let videoDuration = $state<number | null>(null)
  let anchorIndex = $state(0)
  let anchorTime = $state('00:00.0')
  let error = $state('')
  let info = $state('')
  let busy = $state(false)

  $effect(() => {
    if (!targetProjectId && projects.length > 0) targetProjectId = projects[0].id
  })

  const selectedProject = $derived(projects.find(p => p.id === targetProjectId) ?? null)
  const videoPath = $derived(target === 'new' ? newVideoPath : (selectedProject?.video_path ?? ''))

  const preview = $derived.by(() => {
    if (!log) return null
    const anchor: Anchor = { eventIndex: Number(anchorIndex), videoTimeS: parseTime(anchorTime) ?? 0 }
    return mapLiveLogEvents(log, anchor, config, videoDuration)
  })

  function parseTime(v: string): number | null {
    const s = v.trim()
    if (!s) return null
    if (s.includes(':')) {
      const parts = s.split(':')
      if (parts.length === 2) {
        const m = Number(parts[0])
        const sec = Number(parts[1])
        if (!Number.isFinite(m) || !Number.isFinite(sec)) return null
        return m * 60 + sec
      }
      if (parts.length === 3) {
        const h = Number(parts[0])
        const m = Number(parts[1])
        const sec = Number(parts[2])
        if (!Number.isFinite(h) || !Number.isFinite(m) || !Number.isFinite(sec)) return null
        return h * 3600 + m * 60 + sec
      }
      return null
    }
    const n = Number(s)
    return Number.isFinite(n) ? n : null
  }

  function detailText(values?: Record<string, string>): string {
    if (!values) return ''
    return Object.entries(values)
      .map(([id, value]) => `${detalleNames[id] || id}: ${value}`)
      .join(', ')
  }

  async function pickLog() {
    error = ''
    info = ''
    try {
      const path = await open({ multiple: false, filters: [{ name: 'JSON', extensions: ['json'] }] })
      if (!path) return
      const text = await readTextFile(path as string)
      const parsed = parseLiveLog(JSON.parse(text))
      if (!parsed.ok) {
        error = parsed.error
        return
      }
      log = parsed.value
      anchorIndex = 0
      anchorTime = '00:00.0'
      videoDuration = null
      await loadButtonConfig()
      info = `Log "${parsed.value.session.name}" cargado: ${parsed.value.events.length} eventos.`
    } catch (e) {
      error = `No se pudo leer el log: ${String(e)}`
    }
  }

  async function loadButtonConfig() {
    config = {}
    configBotoneraId = ''
    detalleNames = {}
    if (!log) return
    try {
      let botoneraId = target === 'existing' ? (selectedProject?.botonera_id ?? '') : ''
      if (!botoneraId) {
        const all = await invoke<Botonera[]>('get_botoneras')
        botoneraId = all.find(b => b.id === log?.botonera.id)?.id ?? ''
      }
      if (!botoneraId) return
      configBotoneraId = botoneraId
      const [buttons, defs] = await Promise.all([
        invoke<TagButton[]>('get_buttons', { botoneraId }),
        invoke<DetalleDef[]>('get_detalle_defs', { botoneraId }),
      ])
      const map: Record<string, Config> = {}
      for (const b of buttons) {
        map[b.code] = {
          mode: b.mode,
          label: b.label,
          color: b.color,
          pre_seconds: b.pre_seconds || 0,
          post_seconds: b.post_seconds || 0,
        }
      }
      config = map
      const names: Record<string, string> = {}
      for (const d of defs) names[d.id] = d.name
      detalleNames = names
    } catch (e) {
      console.warn('No se pudo cargar la botonera para pre/post y detalles:', e)
    }
  }

  async function probeDuration() {
    videoDuration = null
    if (!videoPath) return
    try {
      const url = await invoke<string>('get_video_url', { path: videoPath })
      const v = document.createElement('video')
      v.preload = 'metadata'
      v.src = url
      v.onloadedmetadata = () => {
        if (Number.isFinite(v.duration) && v.duration > 0) videoDuration = v.duration
      }
    } catch (e) {
      console.warn('No se pudo leer la duración del vídeo:', e)
    }
  }

  async function pickVideo() {
    const path = await open({ multiple: false, filters: [{ name: 'Vídeo', extensions: ['mp4', 'mkv', 'mov', 'avi', 'webm'] }] })
    if (!path) return
    newVideoPath = path as string
    await probeDuration()
  }

  async function confirmImport() {
    if (!log || !preview || !preview.ok || busy) return
    if (!newProjectName.trim() && target === 'new') {
      error = 'Pon un nombre para el proyecto nuevo.'
      return
    }
    if (!videoPath && target === 'new') {
      error = 'Selecciona el vídeo descargado.'
      return
    }
    busy = true
    error = ''
    const currentLog = log
    try {
      let project: Project
      if (target === 'new') {
        const all = await invoke<Botonera[]>('get_botoneras')
        const matched = all.find(b => b.id === currentLog.botonera.id)
        project = {
          id: makeId(),
          name: newProjectName.trim(),
          video_path: newVideoPath,
          created_at: new Date().toISOString(),
          source_type: 'file',
          botonera_id: matched?.id || configBotoneraId || undefined,
          folder_id: activeFolderId && activeFolderId !== 'unfiled' ? activeFolderId : undefined,
        }
        await invoke('create_project', { project })
      } else {
        if (!selectedProject) {
          error = 'Selecciona un proyecto existente.'
          return
        }
        project = selectedProject
      }

      for (const m of preview.events) {
        const event: TagEvent = {
          id: makeId(),
          project_id: project.id,
          code: m.code,
          label: m.label,
          color: m.color,
          mode: m.mode,
          start_time: m.start,
          end_time: m.end,
          created_at: new Date().toISOString(),
          flagged: m.flagged === true,
          detalle_values:
            m.detalle_values && Object.keys(m.detalle_values).length > 0
              ? JSON.stringify(m.detalle_values)
              : undefined,
        }
        addEvent(event)
        saveEvent(event)
      }
      await flushQueue()
      onImported?.(project, preview.events.length)
      onClose()
    } catch (e) {
      error = `No se pudo importar: ${String(e)}`
    } finally {
      busy = false
    }
  }
</script>

<div class="overlay" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) onClose() }}>
  <div class="modal" role="dialog" aria-modal="true" aria-label="Importar log móvil" tabindex="-1" onmousedown={(e) => e.stopPropagation()}>
    <header>
      <h2>Importar log de móvil</h2>
      <button class="close" type="button" onclick={onClose} aria-label="Cerrar">×</button>
    </header>

    <div class="body">
      <div class="row">
        <button class={target === 'existing' ? 'tab active' : 'tab'} type="button" onclick={() => { target = 'existing'; void loadButtonConfig(); void probeDuration() }}>Proyecto existente</button>
        <button class={target === 'new' ? 'tab active' : 'tab'} type="button" onclick={() => { target = 'new'; void loadButtonConfig(); void probeDuration() }}>Nuevo proyecto</button>
      </div>

      <button class="primary" type="button" onclick={pickLog}>{log ? 'Cambiar log JSON' : 'Seleccionar log JSON'}</button>

      {#if error}<p class="error">{error}</p>{/if}
      {#if info}<p class="info">{info}</p>{/if}

      {#if log}
        <div class="section">
          <h3>Sesiones y destino</h3>
          {#if target === 'existing'}
            <label>
              Proyecto
              <select bind:value={targetProjectId} onchange={() => { void loadButtonConfig(); void probeDuration() }}>
                <option value="">— seleccionar —</option>
                {#each projects as p (p.id)}
                  <option value={p.id}>{p.name}</option>
                {/each}
              </select>
            </label>
          {:else}
            <label>
              Nombre del proyecto
              <input bind:value={newProjectName} placeholder="Partido / sesión" />
            </label>
            <div class="row">
              <input class="path" value={newVideoPath} readonly placeholder="Vídeo descargado" />
              <button type="button" onclick={pickVideo}>Elegir vídeo</button>
            </div>
          {/if}
          <p class="hint">Sesión: {log.session.name} · {log.events.length} eventos · botonera: {log.botonera.name}</p>
        </div>

        <div class="section">
          <h3>Ancla manual (1 evento)</h3>
          <div class="anchor">
            <div>
              <strong>Evento ancla</strong>
              <select bind:value={anchorIndex}>
                {#each log.events as ev, i (ev.id)}
                  <option value={i}>{formatOffset(ev.press_offset_s)} · {ev.code} {ev.label}</option>
                {/each}
              </select>
            </div>
            <label>
              Tiempo vídeo del ancla (mm:ss)
              <input bind:value={anchorTime} placeholder="00:00.0" />
            </label>
          </div>
          <p class="hint">El resto de eventos se desplazan conservando la diferencia de tiempos del log.</p>
          {#if videoDuration}
            <p class="hint">Duración del vídeo: {formatOffset(videoDuration)}</p>
          {/if}
        </div>

        <div class="section">
          <h3>Previsualización</h3>
          {#if preview && !preview.ok}
            <p class="error">{preview.error}</p>
          {:else if preview}
            <p class="hint">
              {preview.events.length} eventos a crear ·
              {preview.events.filter(e => e.warning).length} avisos
            </p>
            <div class="table-wrap">
              <table>
                <thead><tr><th>Fav</th><th>Offset</th><th>Código</th><th>Detalles</th><th>Inicio</th><th>Fin</th><th>Aviso</th></tr></thead>
                <tbody>
                  {#each preview.events as e, i (i)}
                    <tr>
                      <td>{e.flagged ? '★' : ''}</td>
                      <td>{formatOffset(e.source.press_offset_s)}</td>
                      <td>{e.code}</td>
                      <td class="details">{detailText(e.detalle_values)}</td>
                      <td>{e.start.toFixed(1)}</td>
                      <td>{e.end.toFixed(1)}</td>
                      <td class="warn">{e.warning ?? ''}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>
            {#if preview.warnings.length > 0}
              <ul class="warnings">
                {#each preview.warnings.slice(0, 8) as w, i (i)}<li>{w}</li>{/each}
              </ul>
            {/if}
          {/if}
        </div>
      {/if}
    </div>

    <footer>
      <button type="button" onclick={onClose}>Cancelar</button>
      <button class="primary" type="button" disabled={!log || !preview?.ok || busy} onclick={confirmImport}>
        {busy ? 'Importando...' : 'Importar y crear eventos'}
      </button>
    </footer>
  </div>
</div>

<style>
  .overlay { position: fixed; inset: 0; z-index: 200; background: rgba(2, 6, 23, 0.72); display: flex; align-items: center; justify-content: center; padding: 20px; }
  .modal { width: min(820px, 96vw); max-height: 90vh; display: flex; flex-direction: column; background: #0f172a; color: #e2e8f0; border: 1px solid #334155; border-radius: 12px; overflow: hidden; }
  header, footer { display: flex; align-items: center; justify-content: space-between; padding: 12px 16px; background: #111827; }
  h2 { margin: 0; font-size: 18px; }
  h3 { margin: 0 0 8px; font-size: 14px; color: #93c5fd; }
  .close { border: 0; background: transparent; color: #94a3b8; font-size: 26px; line-height: 1; }
  .body { overflow-y: auto; padding: 14px 16px; display: flex; flex-direction: column; gap: 12px; }
  .row { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
  button { border: 1px solid #334155; background: #1e293b; color: #e2e8f0; border-radius: 6px; padding: 7px 11px; }
  button.primary { background: #b91c1c; border-color: #dc2626; }
  button:disabled { opacity: 0.45; cursor: not-allowed; }
  .tab.active { background: #1d4ed8; border-color: #3b82f6; }
  .section { border: 1px solid #243244; border-radius: 8px; padding: 10px; display: flex; flex-direction: column; gap: 8px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 12px; color: #94a3b8; flex: 1; }
  input, select { border: 1px solid #334155; background: #020617; color: #e2e8f0; border-radius: 6px; padding: 7px 8px; width: 100%; }
  input.path { flex: 1; }
  .anchor { display: grid; grid-template-columns: 1.6fr 1fr; gap: 10px; align-items: end; }
  .anchor strong { display: block; margin-bottom: 4px; font-size: 13px; color: #cbd5e1; }
  .hint, .info { margin: 0; color: #94a3b8; font-size: 12px; }
  .info { color: #bfdbfe; }
  .error { margin: 0; color: #fca5a5; font-size: 13px; }
  .table-wrap { max-height: 220px; overflow: auto; border: 1px solid #243244; border-radius: 6px; }
  table { width: 100%; border-collapse: collapse; font-size: 12px; }
  th, td { padding: 5px 7px; border-bottom: 1px solid #1e293b; text-align: left; }
  th { position: sticky; top: 0; background: #111827; color: #93c5fd; }
  .warn { color: #facc15; }
  .details { color: #c4b5fd; max-width: 200px; overflow-wrap: anywhere; }
  .warnings { margin: 0; padding-left: 18px; color: #facc15; font-size: 11px; }
</style>
