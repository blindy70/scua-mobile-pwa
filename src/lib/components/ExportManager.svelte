<script lang="ts">
  import { invoke } from '@tauri-apps/api/core'
  import { events, selectedEventIds, filteredEvents } from '../stores/eventStore'
  import { videoPath } from '../stores/videoStore'
  import { currentProject } from '../stores/projectStore'
  import type { ClipExport, DetalleDef, TagEvent } from '../types'
  import { join } from '@tauri-apps/api/path'
  import { open } from '@tauri-apps/plugin-dialog'
  import { hasFullAccess } from '../stores/licenseStore'
  import { get } from 'svelte/store'
  import VideoRelinkModal from './VideoRelinkModal.svelte'

  let { show, onclose, botoneraCodes, detalleDefs }: {
    show: boolean
    onclose: () => void
    botoneraCodes?: { code: string; accion: string }[]
    detalleDefs?: DetalleDef[]
  } = $props()

  function detalleSummary(detalleValues: string | undefined): string {
    if (!detalleValues) return ''
    try {
      const map: Record<string, string> = JSON.parse(detalleValues)
      const parts: string[] = []
      for (const [defId, val] of Object.entries(map)) {
        const def = detalleDefs?.find(d => d.id === defId)
        parts.push(`${def?.name ?? defId}: ${val}`)
      }
      return parts.join(', ')
    } catch { return '' }
  }

  function escapeXml(s: string): string {
    return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
  }

  function splitDetalles(json: string | undefined): [string, string] {
    if (!json) return ['', '']
    try {
      const values = Object.values(JSON.parse(json) as Record<string, string>)
      return [values[0] ?? '', values[1] ?? '']
    } catch { return ['', ''] }
  }

  function manualOriginCells(e: TagEvent): [string, string, string, string, string, string] {
    const [s1, s2] = splitDetalles(e.start_detalles)
    const [e1, e2] = splitDetalles(e.end_detalles)
    return [
      e.start_action ?? 'manual', s1, s2,
      e.end_action ?? 'manual', e1, e2,
    ]
  }

  function formatTime(s: number): string {
    if (isNaN(s)) return '00:00'
    const m = Math.floor(s / 60)
    const sec = Math.floor(s % 60)
    return `${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
  }

  function sanitizeFilenameSegment(s: string): string {
    return s
      .replace(/[\\/:*?"<>|\u0000-\u001f]/g, '-')
      .replace(/\s+/g, '-')
      .replace(/-{2,}/g, '-')
      .replace(/^-+|-+$/g, '')
  }

  function formatTimeStamp(t: number): string {
    if (isNaN(t)) return '00-00'
    const h = Math.floor(t / 3600)
    const m = Math.floor((t % 3600) / 60)
    const s = Math.floor(t % 60)
    const mm = String(m).padStart(2, '0')
    const ss = String(s).padStart(2, '0')
    return h > 0 ? `${String(h).padStart(2, '0')}-${mm}-${ss}` : `${mm}-${ss}`
  }

  function detalleValuesSlug(json: string | undefined): string {
    if (!json) return ''
    try {
      const vals = Object.values(JSON.parse(json) as Record<string, string>)
        .filter(v => typeof v === 'string' && v.trim())
        .map(v => sanitizeFilenameSegment(v.trim()))
        .filter(v => v)
      return vals.join('-')
    } catch { return '' }
  }

  type NamingScheme =
    | 'evento_detalle_tiempo_proyecto'
    | 'evento_detalle_proyecto_tiempo'
    | 'evento_tiempo'
    | 'evento_detalle_tiempo'
    | 'detalle_evento_tiempo'
    | 'proyecto_evento_tiempo'
    | 'proyecto_evento_detalle_tiempo'
    | 'tiempo_evento'

  type ClipSort = 'time_asc' | 'time_desc' | 'code_asc' | 'det_asc' | 'dur_desc' | 'fav_asc'

  const NAMING_SCHEMES: { value: NamingScheme; label: string; example: string }[] = [
    { value: 'evento_detalle_tiempo_proyecto', label: 'Evento + Detalle + Tiempo + Proyecto', example: 'gol_centro_02-15_RealMadrid-Barcelona.mp4' },
    { value: 'evento_detalle_proyecto_tiempo', label: 'Evento + Detalle + Proyecto + Tiempo', example: 'gol_centro_RealMadrid-Barcelona_02-15.mp4' },
    { value: 'evento_tiempo', label: 'Evento + Tiempo', example: 'gol_02-15.mp4' },
    { value: 'evento_detalle_tiempo', label: 'Evento + Detalle + Tiempo', example: 'gol_centro_02-15.mp4' },
    { value: 'detalle_evento_tiempo', label: 'Detalle + Evento + Tiempo', example: 'centro_gol_02-15.mp4' },
    { value: 'proyecto_evento_tiempo', label: 'Proyecto + Evento + Tiempo', example: 'RealMadrid-Barcelona_gol_02-15.mp4' },
    { value: 'proyecto_evento_detalle_tiempo', label: 'Proyecto + Evento + Detalle + Tiempo', example: 'RealMadrid-Barcelona_gol_centro_02-15.mp4' },
    { value: 'tiempo_evento', label: 'Tiempo + Evento', example: '02-15_gol.mp4' },
  ]

  const SORT_OPTIONS: { value: ClipSort; label: string }[] = [
    { value: 'time_asc', label: 'Cronológico (menor a mayor tiempo)' },
    { value: 'time_desc', label: 'Cronológico inverso (mayor a menor tiempo)' },
    { value: 'code_asc', label: 'Por código (A-Z)' },
    { value: 'det_asc', label: 'Por detalle (A-Z)' },
    { value: 'dur_desc', label: 'Por duración (mayor a menor)' },
    { value: 'fav_asc', label: 'Por favoritos (orden de la sección)' },
  ]

  let namingScheme = $state<NamingScheme>('evento_detalle_tiempo_proyecto')
  let clipSort = $state<ClipSort>('time_asc')
  let numberedNaming = $state(false)

  try {
    const raw = localStorage.getItem('scua:export-naming')
    if (raw) {
      const c = JSON.parse(raw) as { scheme?: string; sort?: string; numbered?: boolean }
      if (c.scheme && NAMING_SCHEMES.some(s => s.value === c.scheme)) namingScheme = c.scheme as NamingScheme
      if (c.sort && SORT_OPTIONS.some(o => o.value === c.sort)) clipSort = c.sort as ClipSort
      if (typeof c.numbered === 'boolean') numberedNaming = c.numbered
    }
  } catch { /* config inválida: se usan los valores por defecto */ }

  $effect(() => {
    localStorage.setItem('scua:export-naming', JSON.stringify({ scheme: namingScheme, sort: clipSort, numbered: numberedNaming }))
  })

  function currentProjectSlug(): string {
    const name = $currentProject?.name?.trim()
    return name ? sanitizeFilenameSegment(name) : ''
  }

  function metadataFilename(ext: 'csv' | 'xml'): string {
    const p = currentProjectSlug()
    return p ? `${p}_events.${ext}` : `events.${ext}`
  }

  function buildClipName(e: TagEvent, index: number, numWidth: number): string {
    const code = sanitizeFilenameSegment(e.code) || 'evento'
    const stamp = formatTimeStamp(e.start_time)
    const det = detalleValuesSlug(e.detalle_values)
    const proj = currentProjectSlug()

    let segments: string[] = []
    switch (namingScheme) {
      case 'evento_detalle_proyecto_tiempo': segments = [code, det, proj, stamp]; break
      case 'evento_tiempo': segments = [code, stamp]; break
      case 'evento_detalle_tiempo': segments = [code, det, stamp]; break
      case 'detalle_evento_tiempo': segments = [det, code, stamp]; break
      case 'proyecto_evento_tiempo': segments = [proj, code, stamp]; break
      case 'proyecto_evento_detalle_tiempo': segments = [proj, code, det, stamp]; break
      case 'tiempo_evento': segments = [stamp, code]; break
      default: segments = [code, det, stamp, proj]
    }

    const parts = segments.filter(Boolean)
    let base = parts.length > 0 ? parts.join('_') : stamp || 'evento'
    if (numberedNaming) base = `${String(index + 1).padStart(numWidth, '0')}_${base}`
    return base
  }

  function sortClips(clips: TagEvent[]): TagEvent[] {
    const list = clips.slice()
    switch (clipSort) {
      case 'time_desc':
        return list.sort((a, b) => b.start_time - a.start_time)
      case 'code_asc':
        return list.sort((a, b) => a.code.localeCompare(b.code, 'es', { sensitivity: 'base' }) || a.start_time - b.start_time)
      case 'det_asc':
        return list.sort((a, b) => detalleValuesSlug(a.detalle_values).localeCompare(detalleValuesSlug(b.detalle_values), 'es', { sensitivity: 'base' }) || a.start_time - b.start_time)
      case 'dur_desc':
        return list.sort((a, b) => (durationSeconds(b) - durationSeconds(a)) || a.start_time - b.start_time)
      case 'fav_asc':
        return list.sort((a, b) => {
          const ao = a.flagged ? a.fav_order ?? Number.MAX_SAFE_INTEGER : Number.MAX_SAFE_INTEGER
          const bo = b.flagged ? b.fav_order ?? Number.MAX_SAFE_INTEGER : Number.MAX_SAFE_INTEGER
          if (ao !== bo) return ao - bo
          return a.start_time - b.start_time
        })
      default:
        return list.sort((a, b) => a.start_time - b.start_time)
    }
  }

  function durationSeconds(e: TagEvent): number {
    if (e.mode === 'etiqueta') return 0
    return Math.round(e.end_time - e.start_time)
  }

  let exportPath = $state('')
  let isExporting = $state(false)
  let results = $state<string[]>([])
  let exportFormat = $state<'clip' | 'csv' | 'xml'>('clip')
  let clipMode = $state<'separate' | 'merged'>('separate')
  let relinkMissingPath = $state('')

  async function pickFolder() {
    const path = await open({
      directory: true,
      defaultPath: 'scua-export',
    })
    if (path) exportPath = path
  }

  async function startExport() {
    if (!exportPath) return
    if (!get(hasFullAccess)) return
    isExporting = true
    results = []

    if (exportFormat === 'clip') {
      let clips: TagEvent[]
      if ($selectedEventIds.size > 0) {
        clips = $filteredEvents.filter(e => $selectedEventIds.has(e.id) && e.mode !== 'etiqueta')
      } else {
        clips = $filteredEvents.filter(e => e.mode !== 'etiqueta')
      }

      if (clips.length === 0) {
        results = ['No hay eventos de video para exportar (las etiquetas no generan clips)']
        isExporting = false
        return
      }

      if ($videoPath && !(await invoke<boolean>('path_exists', { path: $videoPath }))) {
        relinkMissingPath = $videoPath
        isExporting = false
        return
      }

      const nameCounts = new Map<string, number>()
      const nextClipName = (base: string): string => {
        const n = (nameCounts.get(base) ?? 0) + 1
        nameCounts.set(base, n)
        return n === 1 ? `${base}.mp4` : `${base}_${n}.mp4`
      }

      const ordered = sortClips(clips)
      const numWidth = Math.max(3, String(ordered.length).length)
      const exportClips: ClipExport[] = await Promise.all(ordered.map(async (event, index) => ({
        input_path: $videoPath,
        output_path: await join(exportPath, nextClipName(buildClipName(event, index, numWidth))),
        start_time: event.start_time,
        end_time: event.end_time,
        label: event.label,
      })))

      try {
        if (clipMode === 'merged') {
          const projName = ($currentProject?.name ?? 'clips').replace(/[\\/:*?"<>|]/g, '_')
          const outputPath = await join(exportPath, `${projName}_merged.mp4`)
          const res = await invoke<string>('merge_clips', { clips: exportClips, outputPath })
          results = [res]
        } else {
          const res = await invoke<string[]>('export_clips', { clips: exportClips })
          results = res
        }
      } catch (e) {
        results = [`Error: ${e}`]
      }
    } else if (exportFormat === 'csv') {
      const accionMap = new Map(botoneraCodes?.map(b => [b.code, b.accion]) ?? [])
      const csvEvents = $events
      const csvRows = ['id;code;accion;label;start_time;end_time;duracion;created_at;detalle_values;inicio_accion;inicio_detalle_1;inicio_detalle_2;fin_accion;fin_detalle_1;fin_detalle_2']
      for (const e of csvEvents) {
        const accion = accionMap.get(e.code) ?? ''
        const dur = durationSeconds(e)
        const st = formatTime(e.start_time)
        const et = formatTime(e.end_time)
        if (e.mode === 'manual') {
          const [ia, is1, is2, fa, fs1, fs2] = manualOriginCells(e)
          csvRows.push(`${e.id};${e.code};${accion};"${e.label}";${st};${et};${dur};${e.created_at};"${detalleSummary(e.detalle_values)}";"${ia}";"${is1}";"${is2}";"${fa}";"${fs1}";"${fs2}"`)
        } else {
          csvRows.push(`${e.id};${e.code};${accion};"${e.label}";${st};${et};${dur};${e.created_at};"${detalleSummary(e.detalle_values)}";;;;;;`)
        }
      }
      const csvPath = await join(exportPath, metadataFilename('csv'))
      try {
        await invoke('write_export_file', { path: csvPath, content: csvRows.join('\n') })
        results = [`CSV exportado a: ${csvPath} (${csvEvents.length} eventos)`]
      } catch (e) {
        results = [`Error al exportar CSV: ${e}`]
      }
    } else if (exportFormat === 'xml') {
      const xmlEvents = $events
      let xml = '<?xml version="1.0" encoding="UTF-8"?>\n<events>\n'
      for (const e of xmlEvents) {
        let extra = ` detalle="${escapeXml(detalleSummary(e.detalle_values))}"`
        if (e.mode === 'manual') {
          const [ia, is1, is2, fa, fs1, fs2] = manualOriginCells(e)
          extra += ` inicio_accion="${escapeXml(ia)}" inicio_detalle_1="${escapeXml(is1)}" inicio_detalle_2="${escapeXml(is2)}" fin_accion="${escapeXml(fa)}" fin_detalle_1="${escapeXml(fs1)}" fin_detalle_2="${escapeXml(fs2)}"`
        }
        xml += `  <event id="${escapeXml(e.id)}" code="${escapeXml(e.code)}" label="${escapeXml(e.label)}" start="${formatTime(e.start_time)}" end="${formatTime(e.end_time)}" duracion="${durationSeconds(e)}" created="${escapeXml(e.created_at)}"${extra} />\n`
      }
      xml += '</events>'
      const xmlPath = await join(exportPath, metadataFilename('xml'))
      try {
        await invoke('write_export_file', { path: xmlPath, content: xml })
        results = [`XML exportado a: ${xmlPath} (${xmlEvents.length} eventos)`]
      } catch (e) {
        results = [`Error al exportar XML: ${e}`]
      }
    }

    isExporting = false
  }

  function getEventCount(): number {
    if (exportFormat === 'clip') {
      if ($selectedEventIds.size > 0) return $selectedEventIds.size
      return $filteredEvents.length
    }
    return $events.length
  }

  let eventCount = $derived(getEventCount())

  let exportPreview = $derived.by(() => {
    if (exportFormat !== 'clip' || clipMode !== 'separate') return []
    const base = $selectedEventIds.size > 0
      ? $filteredEvents.filter(e => $selectedEventIds.has(e.id) && e.mode !== 'etiqueta')
      : $filteredEvents.filter(e => e.mode !== 'etiqueta')
    const sorted = sortClips(base)
    const numWidth = Math.max(3, String(sorted.length).length)
    return sorted.slice(0, 3).map((e, i) => buildClipName(e, i, numWidth))
  })
</script>

{#if show}
    <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) onclose() }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[480px] p-6 flex flex-col max-h-[90vh]" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="text-lg font-semibold text-content mb-4 shrink-0">Exportar Clips</h2>

      <div class="flex-1 min-h-0 overflow-y-auto">
      {#if !$videoPath}
        <p class="text-yellow-400 text-sm mb-4">No hay ningún video cargado. Abre un proyecto primero.</p>
      {:else if eventCount === 0}
        <p class="text-yellow-400 text-sm mb-4">No hay eventos para exportar. Etiqueta algunos momentos en el video.</p>
      {:else}
        <div class="space-y-4">
          <div>
            <label for="exportFormat" class="block text-sm text-content-secondary mb-1">Formato de exportación</label>
            <select id="exportFormat" bind:value={exportFormat} class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm">
              <option value="clip">Clips de Video (MP4)</option>
              <option value="csv">CSV (metadatos)</option>
              <option value="xml">XML (metadatos)</option>
            </select>
          </div>

          {#if exportFormat === 'clip'}
            <div>
              <label for="clipMode" class="block text-sm text-content-secondary mb-1">Modo de exportación de video</label>
              <select id="clipMode" bind:value={clipMode} class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm">
                <option value="separate">Archivos separados (uno por evento)</option>
                <option value="merged">Un solo archivo (todos agrupados uno detrás de otro)</option>
              </select>
            </div>
          {/if}

          {#if exportFormat === 'clip' && clipMode === 'separate'}
            <div class="bg-surface rounded-lg border border-border p-3 space-y-3">
              <p class="block text-sm font-medium text-content">Nomenclatura y orden</p>

              <div>
                <label for="exportScheme" class="block text-sm text-content-secondary mb-1">Esquema de nombre</label>
                <select id="exportScheme" bind:value={namingScheme} class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm">
                  {#each NAMING_SCHEMES as s}
                    <option value={s.value}>{s.label}</option>
                  {/each}
                </select>
                <p class="text-xs text-content-dim mt-1">Ejemplo: <span class="text-blue-400">{NAMING_SCHEMES.find(s => s.value === namingScheme)?.example}</span></p>
              </div>

              <div>
                <label for="exportSort" class="block text-sm text-content-secondary mb-1">Orden de los cortes</label>
                <select id="exportSort" bind:value={clipSort} class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm">
                  {#each SORT_OPTIONS as o}
                    <option value={o.value}>{o.label}</option>
                  {/each}
                </select>
              </div>

              <label class="flex items-center gap-2 text-sm text-content-secondary cursor-pointer">
                <input type="checkbox" bind:checked={numberedNaming} class="accent-green-600" />
                Numerar los ficheros (001_, 002_, …)
              </label>

              {#if exportPreview.length > 0}
                <div class="text-xs text-content-dim">
                  <p class="mb-1">Vista previa de nombres:</p>
                  {#each exportPreview as p}
                    <code class="block truncate text-blue-400">{p}.mp4</code>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}

            <div>
              <label for="exportPath" class="block text-sm text-content-secondary mb-1">Carpeta de destino</label>
              <div class="flex gap-2">
                <input id="exportPath" type="text" bind:value={exportPath} readonly placeholder="Selecciona carpeta..." class="flex-1 bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm" />
                <button onclick={pickFolder} class="px-3 py-2 bg-primary hover:bg-primary-hover text-content-inverse rounded-lg text-sm transition-colors">Examinar</button>
              </div>
            </div>

            <div class="bg-surface-raised rounded-lg px-3 py-2 text-sm text-content-secondary">
              {#if exportFormat === 'clip'}
                {clipMode === 'merged'
                  ? 'Se exportarán los clips agrupados en un único archivo MP4 en la carpeta seleccionada'
                  : 'Se exportarán los clips como archivos MP4 separados en la carpeta seleccionada'}
              {:else}
                Se exportarán TODOS los eventos del proyecto como <code class="text-blue-400">{exportFormat === 'csv' ? metadataFilename('csv') : metadataFilename('xml')}</code> en la carpeta seleccionada
              {/if}
            </div>

          <div class="text-sm text-content-dim">
            Eventos a exportar: <span class="text-content font-medium">{eventCount}</span>
            {#if exportFormat === 'clip'}
              {#if $selectedEventIds.size > 0}
                <span class="text-blue-400"> (seleccionados)</span>
              {:else}
                <span class="text-content-muted"> (todos filtrados)</span>
              {/if}
            {:else}
              <span class="text-content-muted"> (todos los eventos del proyecto)</span>
            {/if}
          </div>

          <button
            onclick={startExport}
    disabled={isExporting || !exportPath}
    class="w-full py-2.5 bg-green-600 hover:bg-green-500 disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm font-medium transition-colors"
          >
            {isExporting ? 'Exportando...' : 'Exportar'}
          </button>
        </div>
      {/if}

      {#if results.length > 0}
        <div class="mt-4 max-h-64 overflow-y-auto bg-surface-raised rounded-lg p-3 text-xs space-y-1">
          {#each results as r}
            <div class:text-green-400={r.startsWith('Exported')} class:text-red-400={r.startsWith('Error')} class:text-blue-400={!r.startsWith('Exported') && !r.startsWith('Error')}>
              {r}
            </div>
          {/each}
        </div>
      {/if}
      </div>

      <button onclick={onclose} class="w-full shrink-0 mt-3 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">
        Cerrar
      </button>
    </div>
  </div>

  <VideoRelinkModal
    open={relinkMissingPath !== ''}
    missingPath={relinkMissingPath}
    onclose={() => relinkMissingPath = ''}
    onlinked={() => startExport()}
  />
{/if}
