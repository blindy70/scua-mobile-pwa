import type { DetalleDef, TagButton } from '../types'

export interface ZoneCell {
  values: Record<string, string>
  label: string
  display: string
  key: string
  col: number
  row: number
}

export interface ZoneGrid {
  cells: ZoneCell[]
  cols: number
  rows: number
  colLabels: string[]
  rowLabels: string[]
  hasHeader: boolean
}

export interface ZoneDim {
  def: DetalleDef
  options: string[]
}

export interface DetalleOrderConfig {
  defs?: string[]
  options?: Record<string, string[]>
  orientation?: Record<string, 'h' | 'v'>
}

export function parseDetalleOrder(json: string | undefined | null): DetalleOrderConfig {
  if (!json) return {}
  try {
    const v = JSON.parse(json)
    return typeof v === 'object' && v !== null ? v : {}
  } catch { return {} }
}

export function parseZoneNames(json: string | undefined | null): Record<string, string> {
  if (!json) return {}
  try {
    const v = JSON.parse(json)
    return typeof v === 'object' && v !== null ? v : {}
  } catch { return {} }
}

export function zoneCellKey(values: Record<string, string>): string {
  return JSON.stringify(Object.entries(values).sort((a, b) => a[0].localeCompare(b[0])))
}

export function parseAssignedDetalleIds(btn: TagButton): string[] {
  try {
    const v = JSON.parse(btn.detalles ?? '[]')
    return Array.isArray(v) ? v.filter(x => typeof x === 'string') : []
  } catch { return [] }
}

function parseOptions(optionsStr: string): string[] {
  try {
    const v = JSON.parse(optionsStr)
    return Array.isArray(v) ? v.filter(o => typeof o === 'string') : []
  } catch { return [] }
}

function orderOptions(def: DetalleDef, config?: string[]): string[] {
  const base = parseOptions(def.options)
  if (config && config.length > 0) {
    const seen = new Set<string>()
    const ordered: string[] = []
    for (const o of config) {
      if (base.includes(o) && !seen.has(o)) { seen.add(o); ordered.push(o) }
    }
    for (const o of base) {
      if (!seen.has(o)) { seen.add(o); ordered.push(o) }
    }
    return ordered
  }
  return base
}

export function resolveZoneDims(btn: TagButton, detalleDefs: DetalleDef[]): ZoneDim[] | null {
  if (btn.detalle_mode !== 'zones') return null
  const assigned = parseAssignedDetalleIds(btn)
  let defs = detalleDefs.filter(d => assigned.includes(d.id) && parseOptions(d.options).length > 0)
  if (defs.length === 0) return null

  const order = parseDetalleOrder(btn.detalle_order)
  const cfgDefs = order.defs ?? []
  if (cfgDefs.length > 0) {
    const seen = new Set<string>()
    const ordered: DetalleDef[] = []
    for (const id of cfgDefs) {
      const d = defs.find(x => x.id === id)
      if (d && !seen.has(id)) { seen.add(id); ordered.push(d) }
    }
    for (const d of defs) {
      if (!seen.has(d.id)) { seen.add(d.id); ordered.push(d) }
    }
    defs = ordered
  } else {
    defs = [...defs].sort((a, b) => a.name.localeCompare(b.name))
  }

  return defs.map(d => ({ def: d, options: orderOptions(d, order.options?.[d.id]) }))
}

export function resolveZoneOrientation(btn: TagButton, dims: ZoneDim[]): Record<string, 'h' | 'v'> {
  const order = parseDetalleOrder(btn.detalle_order)
  const orient = order.orientation ?? {}
  const result: Record<string, 'h' | 'v'> = {}
  const ids = dims.map(d => d.def.id)

  if (ids.length === 1) {
    result[ids[0]] = orient[ids[0]] === 'v' ? 'v' : 'h'
    return result
  }

  if (ids.length >= 2) {
    const hSet = ids.filter(id => orient[id] === 'h')
    const vSet = ids.filter(id => orient[id] === 'v')
    if (hSet.length === 0 && vSet.length === 0) {
      ids.forEach((id, i) => { result[id] = i === 0 ? 'v' : 'h' })
    } else if (hSet.length > 0 && vSet.length === 0) {
      ids.forEach(id => { result[id] = orient[id] === 'h' ? 'h' : 'v' })
    } else if (vSet.length > 0 && hSet.length === 0) {
      ids.forEach(id => { result[id] = orient[id] === 'v' ? 'v' : 'h' })
    } else {
      ids.forEach(id => { result[id] = orient[id] === 'h' || orient[id] === 'v' ? orient[id] : 'v' })
    }
    if (ids.length === 2 && result[ids[0]] === result[ids[1]]) {
      result[ids[1]] = result[ids[0]] === 'h' ? 'v' : 'h'
    }
  }
  return result
}

export function computeZoneGrid(btn: TagButton, detalleDefs: DetalleDef[]): ZoneGrid | null {
  const dims = resolveZoneDims(btn, detalleDefs)
  if (!dims) return null
  const orient = resolveZoneOrientation(btn, dims)

  if (dims.length === 1) {
    const d = dims[0]
    const isH = orient[d.def.id] === 'h'
    const opts = d.options
    const cols = isH ? opts.length : 1
    const rows = isH ? 1 : opts.length
    const cells: ZoneCell[] = []
    for (let i = 0; i < opts.length; i++) {
      const values: Record<string, string> = { [d.def.id]: opts[i] }
      const col = isH ? i : 0
      const row = isH ? 0 : i
      cells.push({ values, label: opts[i], display: opts[i], key: zoneCellKey(values), col, row })
    }
    return {
      cells, cols, rows,
      colLabels: isH ? opts : [],
      rowLabels: isH ? [] : opts,
      hasHeader: false,
    }
  }

  const rowDims = dims.filter(d => orient[d.def.id] === 'h')
  const colDims = dims.filter(d => orient[d.def.id] === 'v')
  const rowOpts = rowDims.map(d => d.options)
  const colOpts = colDims.map(d => d.options)
  const rows = rowOpts.reduce((p, o) => p * o.length, 1)
  const cols = colOpts.reduce((p, o) => p * o.length, 1)
  if (rows === 0 || cols === 0) return null

  const rowCombos: string[][] = [[]]
  for (const opts of rowOpts) {
    const next: string[][] = []
    for (const prefix of rowCombos) {
      for (const o of opts) next.push([...prefix, o])
    }
    rowCombos.splice(0, rowCombos.length, ...next)
  }
  const colCombos: string[][] = [[]]
  for (const opts of colOpts) {
    const next: string[][] = []
    for (const prefix of colCombos) {
      for (const o of opts) next.push([...prefix, o])
    }
    colCombos.splice(0, colCombos.length, ...next)
  }

  const cells: ZoneCell[] = []
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const values: Record<string, string> = {}
      const labelParts: string[] = []
      const displayParts: string[] = []
      rowDims.forEach((d, i) => { values[d.def.id] = rowCombos[r][i]; labelParts.push(rowCombos[r][i]); displayParts.push(rowCombos[r][i]) })
      colDims.forEach((d, i) => { values[d.def.id] = colCombos[c][i]; labelParts.push(colCombos[c][i]) })
      cells.push({
        values,
        label: labelParts.join(' · '),
        display: displayParts.join(' · '),
        key: zoneCellKey(values),
        col: c,
        row: r,
      })
    }
  }

  return {
    cells, cols, rows,
    colLabels: colCombos.map(cc => cc.join(' · ')),
    rowLabels: rowCombos.map(rc => rc.join(' · ')),
    hasHeader: true,
  }
}
