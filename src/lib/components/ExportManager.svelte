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

  function durationSeconds(e: TagEvent): number {
    if (e.mode === 'etiqueta') return 0
    return Math.round(e.end_time - e.start_time)
  }

  let exportPath = $state('')
  let isExporting = $state(false)
  let results = $state<string[]>([])
  let exportFormat = $state<'clip' | 'csv' | 'xml'>('clip')
  let clipMode = $state<'separate' | 'merged'>('separate')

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

      const exportClips: ClipExport[] = await Promise.all(clips.map(async (event, i) => ({
        input_path: $videoPath,
        output_path: await join(exportPath, `${event.code}_${String(i + 1).padStart(3, '0')}.mp4`),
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
      const csvPath = await join(exportPath, 'events.csv')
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
      const xmlPath = await join(exportPath, 'events.xml')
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
</script>

{#if show}
    <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) onclose() }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[480px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="text-lg font-semibold text-content mb-4">Exportar Clips</h2>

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
                Se exportarán TODOS los eventos del proyecto como <code class="text-blue-400">{exportFormat === 'csv' ? 'events.csv' : 'events.xml'}</code> en la carpeta seleccionada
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
        <div class="mt-4 max-h-40 overflow-y-auto bg-surface-raised rounded-lg p-3 text-xs space-y-1">
          {#each results as r}
            <div class:text-green-400={r.startsWith('Exported')} class:text-red-400={r.startsWith('Error')} class:text-blue-400={!r.startsWith('Exported') && !r.startsWith('Error')}>
              {r}
            </div>
          {/each}
        </div>
      {/if}

      <button onclick={onclose} class="w-full mt-3 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">
        Cerrar
      </button>
    </div>
  </div>
{/if}
