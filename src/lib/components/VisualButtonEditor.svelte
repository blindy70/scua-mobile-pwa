<script lang="ts">
  import { onMount } from 'svelte'
  import type { TagButton, DetalleDef } from '../types'
  import { computeZoneGrid, resolveZoneDims, resolveZoneOrientation, parseZoneNames, type DetalleOrderConfig } from '../utils/detalleZones'
  import ZonedButton from './ZonedButton.svelte'

  let { buttons, detalleDefs, onsave, oncancel }: {
    buttons: TagButton[]
    detalleDefs?: DetalleDef[]
    onsave: (buttons: TagButton[]) => Promise<void>
    oncancel: () => void
  } = $props()

  const CELL = 80
  const CANVAS_W = 640
  const CANVAS_H = 400

  let editButtons = $state<TagButton[]>([])

  // Persist unsaved edits to sessionStorage (survives WebView2 page discard)
  const SS_VBE = 'scua:vbeEditButtons'

  function saveEditor() {
    try { sessionStorage.setItem(SS_VBE, JSON.stringify(editButtons)) } catch {}
  }

  function restoreEditor(): TagButton[] | null {
    try {
      const s = sessionStorage.getItem(SS_VBE)
      return s ? JSON.parse(s) as TagButton[] : null
    } catch { return null }
  }

  function clearEditor() {
    try { sessionStorage.removeItem(SS_VBE) } catch {}
  }
  let editingIndex = $state<number | null>(null)
  let drag: { type: 'move' | 'resize-w' | 'resize-h' | 'resize-both'; idx: number; startX: number; startY: number; origX: number; origY: number; origW: number; origH: number } | null = null
  let saveError = $state('')
  let previousMode: 'auto' | 'manual' | 'etiqueta' = 'auto'

  let editForm = $state({
    code: '', color: '#3b82f6', mode: 'auto' as 'auto' | 'manual' | 'etiqueta',
    pre_seconds: 3, post_seconds: 1, atajo: '', links: '[]' as string,
    detalles: '[]' as string, accion: '',
    detalle_mode: 'none' as 'none' | 'zones', detalle_order: '' as string, detalle_zone_names: '{}' as string, detalle_atajos: '{}' as string,
  })

  $effect(() => {
    const m = editForm.mode
    if (previousMode !== m) {
      if (m === 'manual') { editForm.pre_seconds = 0; editForm.post_seconds = 0 }
      else if (m === 'auto' && previousMode === 'manual') { editForm.pre_seconds = 3; editForm.post_seconds = 1 }
      previousMode = m
    }
  })
  let linkedSet = $state<Set<string>>(new Set())
  let selectedDetalleIds = $state<Set<string>>(new Set())
  let detalleError = $state('')

  function parseArraySafe(json: string | undefined | null): string[] {
    if (!json) return []
    try {
      const v = JSON.parse(json)
      return Array.isArray(v) ? v : []
    } catch { return [] }
  }

  function normalizeArrayJson(json: string | undefined, fallback = '[]'): string {
    if (!json) return fallback
    try {
      const v = JSON.parse(json)
      return Array.isArray(v) ? JSON.stringify(v) : fallback
    } catch { return fallback }
  }

  function normalizeButton(b: TagButton): TagButton {
    return {
      id: b.id,
      botonera_id: b.botonera_id ?? '',
      code: b.code,
      label: b.label ?? b.code,
      accion: b.accion ?? '',
      color: b.color,
      mode: b.mode ?? 'auto',
      pre_seconds: b.pre_seconds ?? 3,
      post_seconds: b.post_seconds ?? 1,
      atajo: b.atajo ?? '',
      links: normalizeArrayJson(b.links, '[]'),
      detalles: normalizeArrayJson(b.detalles, '[]'),
      detalle_mode: b.detalle_mode === 'zones' ? 'zones' : 'none',
      detalle_order: typeof b.detalle_order === 'string' ? b.detalle_order : '',
      detalle_zone_names: normalizeZoneNamesJson(b.detalle_zone_names),
      detalle_atajos: normalizeZoneNamesJson(b.detalle_atajos),
      width: b.width && b.width >= 0.5 ? b.width : 1,
      height: b.height && b.height >= 0.5 ? b.height : 1,
      x: b.x ?? 0,
      y: b.y ?? 0,
    }
  }

  onMount(() => {
    const restored = restoreEditor()
    if (restored) {
      editButtons = restored
    } else if (buttons && buttons.length > 0) {
      const parsed = buttons.map(b => normalizeButton(b))
      const allSameOrigin = parsed.length > 1 && parsed.every(b => b.x === parsed[0].x && b.y === parsed[0].y)
      if (allSameOrigin) {
        const cols = Math.floor(CANVAS_W / (CELL + 10))
        parsed.forEach((b, idx) => {
          b.x = (idx % cols) * (CELL + 10) / CELL
          b.y = Math.floor(idx / cols) * (CELL + 10) / CELL
        })
      }
      editButtons = parsed
    }

    // Save unsaved edits when page is about to unload (WebView2 discard)
    const onUnload = () => saveEditor()
    window.addEventListener('beforeunload', onUnload)
    document.addEventListener('visibilitychange', () => {
      if (document.hidden) saveEditor()
    })

    return () => {
      window.removeEventListener('beforeunload', onUnload)
    }
  })

  function startEdit(i: number) {
    const b = editButtons[i]
    editingIndex = i
    detalleError = ''
    previousMode = b.mode
    const defIds = new Set<string>((detalleDefs ?? []).map(d => d.id))
    const keptDetalles = parseArraySafe(normalizeArrayJson(b.detalles)).filter(id => defIds.has(id))
    editForm = { code: b.code, color: b.color, mode: b.mode, pre_seconds: b.pre_seconds, post_seconds: b.post_seconds, atajo: b.atajo, links: b.links, detalles: JSON.stringify(keptDetalles), accion: b.accion ?? '', detalle_mode: b.detalle_mode === 'zones' && keptDetalles.length > 0 ? 'zones' : 'none', detalle_order: typeof b.detalle_order === 'string' ? b.detalle_order : '', detalle_zone_names: normalizeZoneNamesJson(b.detalle_zone_names), detalle_atajos: normalizeZoneNamesJson(b.detalle_atajos) }
    linkedSet = new Set<string>(parseArraySafe(b.links))
    selectedDetalleIds = new Set<string>(keptDetalles)
  }

  function toggleLink(targetId: string) {
    const next = new Set(linkedSet)
    if (next.has(targetId)) next.delete(targetId)
    else next.add(targetId)
    linkedSet = next
  }

  function toggleDetalleDef(defId: string) {
    const next = new Set(selectedDetalleIds)
    if (next.has(defId)) {
      next.delete(defId)
    } else {
      if (next.size >= 2) {
        detalleError = 'Máximo 2 detalles por botón. Desmarca uno antes de asignar otro.'
        return
      }
      next.add(defId)
    }
    detalleError = ''
    selectedDetalleIds = next
    editForm.detalles = JSON.stringify([...next])
    const o = readOrder()
    if (o.defs) o.defs = o.defs.filter(id => id !== defId)
    if (o.options) delete o.options[defId]
    o.orientation = o.orientation ?? {}
    if (!next.has(defId)) {
      delete o.orientation[defId]
    } else if (next.size === 2) {
      const other = [...next].find(id => id !== defId)!
      o.orientation[defId] = o.orientation[other] === 'h' ? 'v' : 'h'
    }
    writeOrder(o)
  }

  function setOrientation(defId: string, orient: 'h' | 'v') {
    const dims = zoneDims
    if (!dims) return
    const o = readOrder()
    o.orientation = o.orientation ?? {}
    o.orientation[defId] = orient
    if (dims.length >= 2) {
      for (const d of dims) {
        if (d.def.id !== defId) o.orientation[d.def.id] = orient === 'h' ? 'v' : 'h'
      }
    }
    writeOrder(o)
  }

  function readOrder(): DetalleOrderConfig {
    try { return JSON.parse(editForm.detalle_order || '{}') } catch { return {} }
  }

  function writeOrder(o: DetalleOrderConfig) {
    editForm.detalle_order = JSON.stringify(o)
  }

  function normalizeZoneNamesJson(json: string | undefined, fallback = '{}'): string {
    if (!json) return fallback
    try {
      const v = JSON.parse(json)
      return typeof v === 'object' && v !== null ? JSON.stringify(v) : fallback
    } catch { return fallback }
  }

  function getZoneName(key: string): string {
    return parseZoneNames(editForm.detalle_zone_names)[key] ?? ''
  }

  function setZoneName(key: string, v: string) {
    const o = parseZoneNames(editForm.detalle_zone_names)
    if (v.trim()) o[key] = v.trim()
    else delete o[key]
    editForm.detalle_zone_names = JSON.stringify(o)
  }

  function pseudoBtn(): TagButton {
    return {
      id: 'preview',
      botonera_id: '',
      code: editForm.code,
      label: editForm.code,
      color: editForm.color,
      mode: editForm.mode,
      pre_seconds: editForm.pre_seconds,
      post_seconds: editForm.post_seconds,
      atajo: editForm.atajo,
      links: '[]',
      detalles: editForm.detalles,
      detalle_mode: editForm.detalle_mode,
      detalle_order: editForm.detalle_order,
      detalle_zone_names: editForm.detalle_zone_names,
      detalle_atajos: editForm.detalle_atajos,
    }
  }

  let zoneDims = $derived.by(() => editForm.detalle_mode === 'zones' ? resolveZoneDims(pseudoBtn(), detalleDefs ?? []) : null)
  let zonePreview = $derived(editForm.detalle_mode === 'zones' ? computeZoneGrid(pseudoBtn(), detalleDefs ?? []) : null)
  let zoneOrient = $derived.by(() => {
    const dims = zoneDims
    return dims ? resolveZoneOrientation(pseudoBtn(), dims) : {}
  })

  function moveZoneOption(defId: string, i: number, dir: -1 | 1) {
    const dims = zoneDims
    if (!dims) return
    const dim = dims.find(d => d.def.id === defId)
    if (!dim) return
    const j = i + dir
    if (j < 0 || j >= dim.options.length) return
    const opts = [...dim.options]
    const tmp = opts[i]; opts[i] = opts[j]; opts[j] = tmp
    const o = readOrder(); o.options = o.options ?? {}; o.options[defId] = opts; writeOrder(o)
  }

  function saveEdit() {
    if (editingIndex === null) return
    const links = JSON.stringify([...linkedSet])
    editButtons[editingIndex] = { ...editButtons[editingIndex], ...editForm, links }
    editingIndex = null
  }

  async function handleSaveAll() {
    saveError = ''
    const normalized = editButtons.map(b => normalizeButton(b))
    try {
      await onsave(normalized)
      clearEditor()
    } catch (e) {
      saveError = `Error al guardar: ${e}`
    }
  }

  function moveButton(i: number, dir: -1 | 1) {
    const j = i + dir
    if (j < 0 || j >= editButtons.length) return
    const arr = [...editButtons]
    const tmp = arr[i]
    arr[i] = arr[j]
    arr[j] = tmp
    editButtons = arr
    if (editingIndex === i) editingIndex = j
    else if (editingIndex === j) editingIndex = i
  }

  function findFreeSpot(w: number, h: number): { x: number; y: number } {
    const step = 10
    for (let gy = 0; gy + h * CELL <= CANVAS_H; gy += step) {
      for (let gx = 0; gx + w * CELL <= CANVAS_W; gx += step) {
        let overlap = false
        for (const b of editButtons) {
          const bx = (b.x ?? 0) * CELL
          const by = (b.y ?? 0) * CELL
          const bw = (b.width ?? 1) * CELL
          const bh = (b.height ?? 1) * CELL
          if (gx < bx + bw && gx + w * CELL > bx && gy < by + bh && gy + h * CELL > by) {
            overlap = true
            break
          }
        }
        if (!overlap) return { x: gx / CELL, y: gy / CELL }
      }
    }
    return { x: 0, y: 0 }
  }

  function addButton() {
    const id = 'btn-' + crypto.randomUUID().slice(0, 8)
    const pos = findFreeSpot(1, 1)
    editButtons = [...editButtons, {
      id, botonera_id: '', code: 'NUEVO', label: '', accion: '', color: '#6b7280', mode: 'auto',
      pre_seconds: 3, post_seconds: 1, atajo: '', links: '[]', detalles: '[]',
      detalle_mode: 'none', detalle_order: '', detalle_zone_names: '{}', detalle_atajos: '{}',
      width: 1, height: 1, x: pos.x, y: pos.y
    }]
    startEdit(editButtons.length - 1)
  }

  function removeButton(i: number) {
    editButtons = editButtons.filter((_, idx) => idx !== i)
    if (editingIndex === i) editingIndex = null
    else if (editingIndex !== null && editingIndex > i) editingIndex--
  }

  const UNASSIGN_KEYS = ['Backspace', 'Delete', 'Escape', ' ']

  function handleAtajoCapture(e: KeyboardEvent) {
    e.preventDefault()
    editForm.atajo = UNASSIGN_KEYS.includes(e.key) ? '' : e.key
  }

  function handleCellAtajoCapture(cellKey: string) {
    return (e: KeyboardEvent) => {
      e.preventDefault()
      const v = UNASSIGN_KEYS.includes(e.key) ? '' : e.key
      const o = parseZoneNames(editForm.detalle_atajos)
      if (v) o[cellKey] = v
      else delete o[cellKey]
      editForm.detalle_atajos = JSON.stringify(o)
    }
  }

  function getCellAtajo(key: string): string {
    return parseZoneNames(editForm.detalle_atajos)[key] ?? ''
  }

  function clearCellAtajo(key: string) {
    const o = parseZoneNames(editForm.detalle_atajos)
    delete o[key]
    editForm.detalle_atajos = JSON.stringify(o)
  }

  function clearButtonAtajo() {
    editForm.atajo = ''
  }

  function getLinkedLabels(btn: TagButton): string {
    const ids: string[] = parseArraySafe(btn.links)
    return ids.map(id => editButtons.find(b => b.id === id)?.code ?? id).join(', ')
  }

  function onCanvasPointerDown(e: PointerEvent, i: number, part: 'body' | 'resize-e' | 'resize-s' | 'resize-se') {
    e.preventDefault()
    e.stopPropagation()
    const b = editButtons[i]
    if (editingIndex !== i) startEdit(i)
    const typeMap: Record<string, 'move' | 'resize-w' | 'resize-h' | 'resize-both'> = {
      body: 'move',
      'resize-e': 'resize-w',
      'resize-s': 'resize-h',
      'resize-se': 'resize-both'
    }
    drag = {
      type: typeMap[part],
      idx: i,
      startX: e.clientX,
      startY: e.clientY,
      origX: (b.x ?? 0),
      origY: (b.y ?? 0),
      origW: (b.width ?? 1),
      origH: (b.height ?? 1)
    }
  }

  function onPointerMove(e: PointerEvent) {
    if (!drag) return
    const dx = (e.clientX - drag.startX) / CELL
    const dy = (e.clientY - drag.startY) / CELL
    const b = editButtons[drag.idx]
    let nx = b.x ?? 0, ny = b.y ?? 0, nw = b.width ?? 1, nh = b.height ?? 1

    if (drag.type === 'move') {
      nx = Math.max(0, drag.origX + dx)
      ny = Math.max(0, drag.origY + dy)
    } else if (drag.type === 'resize-w') {
      nw = Math.max(0.5, drag.origW + dx)
    } else if (drag.type === 'resize-h') {
      nh = Math.max(0.5, drag.origH + dy)
    } else if (drag.type === 'resize-both') {
      nw = Math.max(0.5, drag.origW + dx)
      nh = Math.max(0.5, drag.origH + dy)
    }

    editButtons[drag.idx] = { ...b, x: Math.round(nx * 10) / 10, y: Math.round(ny * 10) / 10, width: Math.round(nw * 10) / 10, height: Math.round(nh * 10) / 10 }
    editButtons = [...editButtons]
  }

  function onPointerUp() {
    drag = null
  }
</script>

<svelte:window
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
/>

<div
  class="h-full w-full bg-surface flex flex-col"
  role="presentation"
>
  <div
    class="flex-1 flex flex-col min-h-0"
    role="presentation"
  >
    <div class="flex items-center justify-between px-5 py-4 border-b border-border flex-shrink-0">
      <h2 class="text-lg font-semibold text-content">Editor de Botonera</h2>
      <button type="button" onclick={() => { clearEditor(); oncancel() }} class="text-content-dim hover:text-content text-xl leading-none">&times;</button>
    </div>

    <div class="flex flex-1 min-h-0 px-4 gap-4">
      <div
        class="canvas-area border-2 border-dashed border-border rounded-xl bg-surface relative overflow-hidden flex-shrink-0"
        style="width:{CANVAS_W}px;height:{CANVAS_H}px"
      >
        {#if editButtons.length === 0}
          <div class="absolute inset-0 flex items-center justify-center text-sm text-content-muted">
            Sin botones. Haz clic en "+ Añadir Botón"
          </div>
        {:else}
          {#each editButtons as btn, i (btn.id)}
            <div
              class="absolute select-none"
              class:z-10={editingIndex === i}
              class:ring-2={editingIndex === i}
              class:ring-blue-400={editingIndex === i}
              role="button"
              tabindex="-1"
              onpointerdown={(e) => onCanvasPointerDown(e, i, 'body')}
              style="left:{(btn.x ?? 0) * CELL}px;top:{(btn.y ?? 0) * CELL}px;width:{(btn.width ?? 1) * CELL}px;height:{(btn.height ?? 1) * CELL}px"
            >
              {#if btn.detalle_mode === 'zones' && detalleDefs && detalleDefs.length > 0}
                <ZonedButton {btn} detalleDefs={detalleDefs} x={0} y={0} w={(btn.width ?? 1) * CELL} h={(btn.height ?? 1) * CELL} recording={false} onTag={() => {}} />
              {:else}
                <div
                  role="presentation"
                  class="absolute inset-0 flex flex-col items-center justify-center rounded-lg text-content-inverse font-bold text-xs shadow-md cursor-grab overflow-hidden"
                  style="background-color: {btn.color};"
                >
                  <span class="text-[25px] leading-tight text-center px-1 truncate max-w-full">{btn.code}</span>
                  {#if btn.atajo}
                    <kbd class="text-[8px] opacity-80 font-mono mt-0.5">{btn.atajo}</kbd>
                  {/if}
                </div>
              {/if}
              {#if editingIndex === i}
                <div
                  role="presentation"
                  onpointerdown={(e) => { e.stopPropagation(); onCanvasPointerDown(e, i, 'resize-e') }}
                  class="absolute right-0 top-0 bottom-0 w-2 cursor-ew-resize bg-white/20 hover:bg-white/40 rounded-r"
                ></div>
                <div
                  role="presentation"
                  onpointerdown={(e) => { e.stopPropagation(); onCanvasPointerDown(e, i, 'resize-s') }}
                  class="absolute bottom-0 left-0 right-0 h-2 cursor-ns-resize bg-white/20 hover:bg-white/40 rounded-b"
                ></div>
                <div
                  role="presentation"
                  onpointerdown={(e) => { e.stopPropagation(); onCanvasPointerDown(e, i, 'resize-se') }}
                  class="absolute -right-1.5 -bottom-1.5 w-3 h-3 cursor-nwse-resize bg-accent border-2 border-white rounded-sm"
                ></div>
              {/if}
            </div>
          {/each}
        {/if}
      </div>

      <div class="flex-1 min-w-0 flex flex-col">
        <div class="flex items-center justify-between flex-shrink-0 mb-3">
          <div class="flex items-center gap-1">
            <button type="button" onclick={addButton} class="px-4 py-1.5 border-2 border-dashed border-border rounded-lg text-content-dim hover:text-content hover:border-gray-400 text-sm transition-colors">
              + Añadir Botón
            </button>
          </div>
          <span class="text-xs text-content-muted">{editButtons.length} botón{editButtons.length !== 1 ? 'es' : ''}</span>
        </div>



        {#if editingIndex !== null}
          <div class="flex-1 overflow-y-auto space-y-3 pr-1">
            <div class="grid grid-cols-2 gap-3">
              <div class="col-span-2">
                <label for="vbe-code" class="block text-xs text-content-secondary mb-1">Código</label>
                <input id="vbe-code" type="text" bind:value={editForm.code} class="w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border" />
              </div>
              <div class="col-span-2">
                <label for="vbe-accion" class="block text-xs text-content-secondary mb-1">Acción</label>
                <input id="vbe-accion" type="text" bind:value={editForm.accion} placeholder="Ej: Saque de portería" class="w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border" />
              </div>
              <div>
                <label for="vbe-color" class="block text-xs text-content-secondary mb-1">Color</label>
                <input id="vbe-color" type="color" bind:value={editForm.color} class="w-full h-8 bg-surface-raised rounded border border-border cursor-pointer" />
              </div>
              <div>
                <label for="vbe-atajo" class="block text-xs text-content-secondary mb-1">Atajo</label>
                <div class="flex gap-1">
                  <input
                    id="vbe-atajo"
                    type="text"
                    value={editForm.atajo}
                    readonly
                    placeholder="Pulsa una tecla..."
                    class="flex-1 min-w-0 bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border cursor-pointer"
                    onfocus={() => {}}
                    onkeydown={handleAtajoCapture}
                  />
                  <button
                    type="button"
                    onclick={clearButtonAtajo}
                    disabled={!editForm.atajo}
                    title="Desasignar atajo (también con Supr/Retroceso/Esc)"
                    class="w-8 h-[34px] flex-shrink-0 flex items-center justify-center rounded bg-surface-raised hover:bg-surface-hover text-content-secondary text-sm disabled:opacity-30 transition-colors"
                  >&#10005;</button>
                </div>
              </div>
              <div>
                <label for="vbe-mode" class="block text-xs text-content-secondary mb-1">Modo</label>
                <select id="vbe-mode" bind:value={editForm.mode} class="w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border">
                  <option value="auto">Automático</option>
                  <option value="manual">Manual</option>
                  <option value="etiqueta">Etiqueta</option>
                </select>
              </div>
              {#if editForm.mode === 'auto' || editForm.mode === 'manual'}
                <div>
                  <label for="vbe-pre" class="block text-xs text-content-secondary mb-1">Pre (seg)</label>
                  <input id="vbe-pre" type="number" bind:value={editForm.pre_seconds} min={editForm.mode === 'manual' ? -30 : 0} max="30" step={editForm.mode === 'manual' ? 1 : 0.5} class="w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border" />
                </div>
                <div>
                  <label for="vbe-post" class="block text-xs text-content-secondary mb-1">Post (seg)</label>
                  <input id="vbe-post" type="number" bind:value={editForm.post_seconds} min={editForm.mode === 'manual' ? -30 : 0} max="30" step={editForm.mode === 'manual' ? 1 : 0.5} class="w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border" />
                </div>
                {#if editForm.mode === 'manual'}
                  <div class="col-span-2 text-xs text-yellow-400 flex items-center">Pulsa una vez para iniciar, otra para finalizar. Pre/Post ajustan el margen del evento.</div>
                {/if}
              {:else}
                <div class="col-span-2 text-xs text-blue-400 flex items-center">Marca una etiqueta en el momento actual (sin video)</div>
              {/if}
            </div>

            <div class="border-t border-border pt-3">
              <span class="block text-xs text-content-secondary mb-2">Al pulsar este botón, también pulsar:</span>
              <div class="flex flex-wrap gap-2">
                {#each editButtons as other (other.id)}
                  {#if other.id !== (editingIndex !== null ? editButtons[editingIndex].id : '')}
                    <label class="flex items-center gap-1.5 text-xs text-content-secondary cursor-pointer bg-surface-raised rounded px-2 py-1 hover:bg-surface-hover transition-colors" class:bg-primary-darker={linkedSet.has(other.id)}>
                      <input type="checkbox" checked={linkedSet.has(other.id)} onchange={() => toggleLink(other.id)} class="accent-primary" />
                      <span class="w-2 h-2 rounded-full" style="background:{other.color}"></span>
                      {other.code}
                    </label>
                  {/if}
                {/each}
                {#if editButtons.length <= 1}
                  <span class="text-xs text-content-muted">No hay otros botones para enlazar</span>
                {/if}
              </div>
            </div>

            {#if detalleDefs && detalleDefs.length > 0}
              <div class="border-t border-border pt-3">
                <span class="block text-xs text-content-secondary mb-2">Detalles asignables a posteriori:</span>
                <div class="flex flex-wrap gap-2">
                  {#each detalleDefs as sd (sd.id)}
                    <label class="flex items-center gap-1.5 text-xs text-content-secondary cursor-pointer bg-surface-raised rounded px-2 py-1 hover:bg-surface-hover transition-colors" class:bg-purple-900={selectedDetalleIds.has(sd.id)}>
                      <input type="checkbox" checked={selectedDetalleIds.has(sd.id)} onchange={() => toggleDetalleDef(sd.id)} class="accent-purple-500" />
                      {sd.name}
                    </label>
                  {/each}
                </div>
                {#if detalleError}
                  <p class="text-red-400 text-xs mt-1">{detalleError}</p>
                {/if}
              </div>
              <div class="border-t border-border pt-3">
                <span class="block text-xs text-content-secondary mb-2">Registro rápido con detalles:</span>
                <div class="flex gap-3">
                  <label class="flex items-center gap-1.5 text-xs text-content-secondary cursor-pointer">
                    <input type="radio" bind:group={editForm.detalle_mode} value="none" class="accent-primary" />
                    Ninguno
                  </label>
                  <label class="flex items-center gap-1.5 text-xs text-content-secondary cursor-pointer" class:opacity-50={selectedDetalleIds.size === 0}>
                    <input type="radio" bind:group={editForm.detalle_mode} value="zones" disabled={selectedDetalleIds.size === 0} class="accent-purple-500" />
                    Zonas (1 clic)
                  </label>
                </div>
                {#if editForm.detalle_mode === 'zones'}
                  {#if zonePreview}
                    <div class="mt-2">
                      <span class="block text-[10px] text-content-muted mb-1">Vista previa (clic central = evento sin detalle):</span>
                      <div class="relative rounded-lg overflow-hidden border border-border select-none" style="width:200px;height:140px">
                        <ZonedButton btn={pseudoBtn()} detalleDefs={detalleDefs} x={0} y={0} w={200} h={140} recording={false} onTag={() => {}} />
                      </div>
                    </div>
                  {/if}
                  {#if zoneDims}
                    <div class="mt-2 space-y-2">
                      <span class="block text-[10px] text-content-muted">Elige la orientación de cada detalle: V (vertical) se muestra en la cabecera superior del botón (una por columna); H (horizontal) rellena las celdas por filas. Con dos detalles, el otro se asigna automáticamente en sentido contrario.</span>
                      {#each zoneDims as dim}
                        <div class="bg-surface-raised rounded p-2">
                          <div class="flex items-center gap-1 mb-1">
                            <span class="text-[10px] font-semibold text-content-secondary flex-1 truncate">{dim.def.name}</span>
                            <div class="flex rounded overflow-hidden border border-border">
                              <button type="button" onclick={() => setOrientation(dim.def.id, 'h')} title="Horizontal (cabecera por fila)" class="px-2 py-0.5 text-[9px] font-semibold transition-colors bg-surface-hover hover:bg-surface text-content-secondary" class:bg-primary={zoneOrient[dim.def.id] === 'h'} class:text-content-inverse={zoneOrient[dim.def.id] === 'h'}>H</button>
                              <button type="button" onclick={() => setOrientation(dim.def.id, 'v')} title="Vertical (columnas)" class="px-2 py-0.5 text-[9px] font-semibold transition-colors bg-surface-hover hover:bg-surface text-content-secondary" class:bg-primary={zoneOrient[dim.def.id] === 'v'} class:text-content-inverse={zoneOrient[dim.def.id] === 'v'}>V</button>
                            </div>
                          </div>
                          {#each dim.options as opt, oi}
                            <div class="flex items-center gap-1 ml-2">
                              <span class="text-[10px] text-content flex-1 truncate">{opt}</span>
                              <button type="button" onclick={() => moveZoneOption(dim.def.id, oi, -1)} disabled={oi === 0} class="w-5 h-5 flex items-center justify-center rounded text-[9px] bg-surface-hover hover:bg-surface text-content-secondary disabled:opacity-30" title="Mover izquierda">◀</button>
                              <button type="button" onclick={() => moveZoneOption(dim.def.id, oi, 1)} disabled={oi === dim.options.length - 1} class="w-5 h-5 flex items-center justify-center rounded text-[9px] bg-surface-hover hover:bg-surface text-content-secondary disabled:opacity-30" title="Mover derecha">▶</button>
                            </div>
                          {/each}
                        </div>
                      {/each}
                    </div>
                  {/if}
                  {#if zonePreview}
                    <div class="mt-2 space-y-1.5">
                      <span class="block text-[10px] text-content-muted">Nombres cortos de zona (opcional): escribe un nombre para cada celda, p. ej. «FP» para un tiro a Favor a Puerta. Si se deja vacío se muestra el valor del detalle horizontal.</span>
                      {#each zonePreview.cells as cell}
                        <div class="flex items-center gap-2">
                          <span class="text-[10px] text-content-secondary w-28 truncate flex-shrink-0" title={cell.label}>{cell.label}</span>
                          <input
                            type="text"
                            value={getZoneName(cell.key)}
                            placeholder="Nombre corto (opcional)"
                            oninput={(e) => setZoneName(cell.key, e.currentTarget.value)}
                            class="flex-1 min-w-0 bg-surface-raised text-content rounded px-2 py-1 text-xs border border-border"
                          />
                          <div class="flex gap-1 flex-shrink-0">
                            <input
                              type="text"
                              value={getCellAtajo(cell.key)}
                              readonly
                              placeholder="AA"
                              title="Atajo de esta celda (pulsa una tecla)"
                              onfocus={() => {}}
                              onkeydown={handleCellAtajoCapture(cell.key)}
                              class="w-12 bg-surface-raised text-content rounded px-1.5 py-1 text-xs border border-border cursor-pointer text-center"
                            />
                            <button
                              type="button"
                              onclick={() => clearCellAtajo(cell.key)}
                              disabled={!getCellAtajo(cell.key)}
                              title="Desasignar atajo (también con Supr/Retroceso/Esc)"
                              class="w-7 flex-shrink-0 flex items-center justify-center rounded bg-surface-raised hover:bg-surface-hover text-content-secondary text-xs disabled:opacity-30 transition-colors"
                            >&#10005;</button>
                          </div>
                        </div>
                      {/each}
                    </div>
                  {/if}
                {/if}
              </div>
            {:else}
              <div class="border-t border-border pt-3">
                <span class="block text-xs text-content-muted">Sin detalles definidos. Gestiona los detalles desde el gestor de botoneras.</span>
              </div>
            {/if}
            <div class="flex gap-2 pt-2 border-t border-border">
              <button type="button" onclick={saveEdit} class="flex-1 py-1.5 bg-primary hover:bg-primary-hover text-content-inverse rounded text-sm transition-colors">Guardar</button>
              <button type="button" onclick={() => editingIndex = null} class="flex-1 py-1.5 bg-surface-raised hover:bg-surface-hover text-content rounded text-sm transition-colors">Cancelar</button>
              <button type="button" onclick={() => { removeButton(editingIndex!); editingIndex = null }} class="py-1.5 px-3 bg-red-600 hover:bg-red-500 text-content-inverse rounded text-sm transition-colors">Eliminar</button>
            </div>
          </div>
        {:else}
          <div class="flex-1 flex items-center justify-center text-sm text-content-muted border-2 border-dashed border-border-light rounded-xl">
            Selecciona un botón en el canvas para editarlo
          </div>
        {/if}
      </div>
    </div>

    <div class="flex gap-2 px-4 pb-4 pt-3 border-t border-border flex-shrink-0">
      <button type="button" onclick={handleSaveAll} class="flex-1 py-2 bg-green-600 hover:bg-green-500 text-content-inverse rounded-lg text-sm font-medium transition-colors">
        Guardar Todo
      </button>
      <button type="button" onclick={() => { clearEditor(); oncancel() }} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">
        Cancelar
      </button>
    </div>
    {#if saveError}
      <p class="text-red-400 text-xs px-4 pb-2">{saveError}</p>
    {/if}
  </div>
</div>
