export type LiveLogMode = 'auto' | 'manual' | 'etiqueta'

export interface MobileDetalleDef {
  id: string
  botonera_id?: string
  name: string
  options: string
}

export interface MobileBotoneraButton {
  id: string
  code: string
  label: string
  color: string
  mode: LiveLogMode
  pre_seconds: number
  post_seconds: number
  sort_order?: number
  x?: number
  y?: number
  width?: number
  height?: number
  atajo?: string
  accion?: string
  links?: string
  detalles?: string
  detalle_mode?: string
  detalle_order?: string
  detalle_zone_names?: string
  detalle_atajos?: string
}

export interface MobileBotoneraFile {
  format: 'scua-mobile-botonera'
  version: 1
  exported_at: string
  botonera: { id: string; name: string }
  detalle_defs: MobileDetalleDef[]
  buttons: MobileBotoneraButton[]
}

export interface LiveLogEvent {
  id: string
  button_id?: string
  code: string
  label: string
  color: string
  mode: LiveLogMode
  press_offset_s: number
  release_offset_s?: number | null
  press_epoch_ms?: number
  release_epoch_ms?: number | null
  detalle_values?: Record<string, string>
  flagged?: boolean
}

export interface LiveLogSession {
  id: string
  name: string
  created_at: string
  started_at_epoch_ms: number
  ended_at_epoch_ms: number
  duration_s: number
}

export interface LiveLogFile {
  format: 'scua-live-log'
  version: 1
  exported_at: string
  session: LiveLogSession
  botonera: { id: string; name: string }
  events: LiveLogEvent[]
}

export interface Anchor {
  eventIndex: number
  videoTimeS: number
}

export interface MappedEvent {
  start: number
  end: number
  source: LiveLogEvent
  code: string
  label: string
  color: string
  mode: LiveLogMode
  detalle_values?: Record<string, string>
  flagged?: boolean
  warning?: string
}

export interface MapResult {
  ok: boolean
  error?: string
  events: MappedEvent[]
  warnings: string[]
}

export function makeId(): string {
  const c = globalThis.crypto as Crypto | undefined
  if (c && typeof c.randomUUID === 'function') return c.randomUUID()
  return `id-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`
}

function isObj(v: unknown): v is Record<string, unknown> {
  return typeof v === 'object' && v !== null
}

function asNum(v: unknown): number | null {
  return typeof v === 'number' && Number.isFinite(v) ? v : null
}

function asStr(v: unknown): string | null {
  return typeof v === 'string' ? v : null
}

function parseDetalleDefs(v: unknown): MobileDetalleDef[] {
  if (!Array.isArray(v)) return []
  const defs: MobileDetalleDef[] = []
  for (const d of v) {
    if (!isObj(d)) continue
    const id = asStr(d.id)
    const name = asStr(d.name)
    if (!id || !name) continue
    defs.push({
      id,
      botonera_id: asStr(d.botonera_id) || undefined,
      name,
      options: asStr(d.options) ?? '[]',
    })
  }
  return defs
}

function parseDetalleValues(v: unknown): Record<string, string> | undefined {
  if (!isObj(v)) return undefined
  const values: Record<string, string> = {}
  for (const [key, value] of Object.entries(v)) {
    if (typeof value === 'string') values[key] = value
  }
  return Object.keys(values).length > 0 ? values : undefined
}

export function parseMobileBotonera(data: unknown): { ok: true; value: MobileBotoneraFile } | { ok: false; error: string } {
  if (!isObj(data)) return { ok: false, error: 'JSON inválido.' }
  if (data.format !== 'scua-mobile-botonera') return { ok: false, error: 'Formato no reconocido (se esperaba scua-mobile-botonera).' }
  if (data.version !== 1) return { ok: false, error: 'Versión no soportada.' }
  if (!isObj(data.botonera) || !asStr(data.botonera.id) || !asStr(data.botonera.name)) return { ok: false, error: 'Botonera inválida.' }
  if (!Array.isArray(data.buttons)) return { ok: false, error: 'Botones inválidos.' }
  const buttons: MobileBotoneraButton[] = []
  for (const b of data.buttons) {
    if (!isObj(b)) continue
    const code = asStr(b.code)
    const label = asStr(b.label) || asStr(b.code) || ''
    const color = asStr(b.color)
    const mode = b.mode === 'auto' || b.mode === 'manual' || b.mode === 'etiqueta' ? b.mode : null
    const id = asStr(b.id) || makeId()
    if (!code || !color || !mode) continue
    buttons.push({
      id,
      code,
      label,
      color,
      mode,
      pre_seconds: asNum(b.pre_seconds) ?? 0,
      post_seconds: asNum(b.post_seconds) ?? 0,
      sort_order: asNum(b.sort_order) ?? undefined,
      x: asNum(b.x) ?? undefined,
      y: asNum(b.y) ?? undefined,
      width: asNum(b.width) ?? undefined,
      height: asNum(b.height) ?? undefined,
      atajo: asStr(b.atajo) || undefined,
      accion: asStr(b.accion) || undefined,
      links: asStr(b.links) || undefined,
      detalles: asStr(b.detalles) || undefined,
      detalle_mode: asStr(b.detalle_mode) || undefined,
      detalle_order: asStr(b.detalle_order) || undefined,
      detalle_zone_names: asStr(b.detalle_zone_names) || undefined,
      detalle_atajos: asStr(b.detalle_atajos) || undefined,
    })
  }
  if (buttons.length === 0) return { ok: false, error: 'La botonera no tiene botones válidos.' }
  return {
    ok: true,
    value: {
      format: 'scua-mobile-botonera',
      version: 1,
      exported_at: asStr(data.exported_at) || new Date().toISOString(),
      botonera: { id: String(data.botonera.id), name: String(data.botonera.name) },
      detalle_defs: parseDetalleDefs(data.detalle_defs),
      buttons,
    },
  }
}

export function parseLiveLog(data: unknown): { ok: true; value: LiveLogFile } | { ok: false; error: string } {
  if (!isObj(data)) return { ok: false, error: 'JSON inválido.' }
  if (data.format !== 'scua-live-log') return { ok: false, error: 'Formato no reconocido (se esperaba scua-live-log).' }
  if (data.version !== 1) return { ok: false, error: 'Versión no soportada.' }
  if (!isObj(data.session) || !isObj(data.botonera) || !Array.isArray(data.events)) return { ok: false, error: 'Estructura de log inválida.' }
  const session: LiveLogSession = {
    id: asStr(data.session.id) || makeId(),
    name: asStr(data.session.name) || 'Sesión',
    created_at: asStr(data.session.created_at) || new Date().toISOString(),
    started_at_epoch_ms: asNum(data.session.started_at_epoch_ms) ?? 0,
    ended_at_epoch_ms: asNum(data.session.ended_at_epoch_ms) ?? 0,
    duration_s: asNum(data.session.duration_s) ?? 0,
  }
  const botonera = { id: asStr(data.botonera.id) || '', name: asStr(data.botonera.name) || 'Botonera' }
  const events: LiveLogEvent[] = []
  for (const e of data.events) {
    if (!isObj(e)) continue
    const code = asStr(e.code)
    const label = asStr(e.label) || asStr(e.code) || ''
    const color = asStr(e.color) || '#888888'
    const mode = e.mode === 'auto' || e.mode === 'manual' || e.mode === 'etiqueta' ? e.mode : null
    const press = asNum(e.press_offset_s)
    if (!code || !mode || press === null) continue
    const release = asNum(e.release_offset_s)
    events.push({
      id: asStr(e.id) || makeId(),
      button_id: asStr(e.button_id) || undefined,
      code,
      label,
      color,
      mode,
      press_offset_s: press,
      release_offset_s: release,
      press_epoch_ms: asNum(e.press_epoch_ms) ?? undefined,
      release_epoch_ms: asNum(e.release_epoch_ms) ?? undefined,
      detalle_values: parseDetalleValues(e.detalle_values),
      flagged: e.flagged === true,
    })
  }
  events.sort((a, b) => a.press_offset_s - b.press_offset_s || a.code.localeCompare(b.code))
  return { ok: true, value: { format: 'scua-live-log', version: 1, exported_at: asStr(data.exported_at) || new Date().toISOString(), session, botonera, events } }
}

export function mapLiveLogEvents(
  log: LiveLogFile,
  anchor: Anchor,
  buttonConfigByCode: Record<string, { mode?: LiveLogMode; label?: string; color?: string; pre_seconds: number; post_seconds: number }>,
  videoDuration?: number | null,
): MapResult {
  const warnings: string[] = []
  if (log.events.length < 1) return { ok: false, error: 'El log no tiene eventos para sincronizar.', events: [], warnings }
  const anchorEvent = log.events[anchor.eventIndex]
  if (!anchorEvent) return { ok: false, error: 'Ancla inválida.', events: [], warnings }
  const offset = anchor.videoTimeS - anchorEvent.press_offset_s
  const events: MappedEvent[] = []
  for (const ev of log.events) {
    const press = ev.press_offset_s
    const release = ev.release_offset_s ?? ev.press_offset_s
    const startRaw = press + offset
    const endRaw = release + offset
    const cfg = buttonConfigByCode[ev.code]
    if (!cfg) warnings.push(`Código "${ev.code}" no encontrado en la botonera del proyecto; se importa con pre/post 0.`)
    const pre = cfg?.pre_seconds ?? 0
    const post = cfg?.post_seconds ?? 0
    let start = Math.max(0, startRaw - pre)
    let end = Math.max(start + 0.1, endRaw + post)
    start = Math.round(start * 10) / 10
    end = Math.round(end * 10) / 10
    if (end <= start) end = Math.round((start + 0.1) * 10) / 10
    let warning: string | undefined
    if (videoDuration && videoDuration > 0) {
      if (start > videoDuration || end < 0) warning = 'Fuera de la duración del vídeo'
      if (start > videoDuration) start = Math.max(0, Math.round((videoDuration - 0.1) * 10) / 10)
      if (end > videoDuration) { end = Math.round(videoDuration * 10) / 10; warning = 'Recortado a la duración del vídeo' }
      if (start < 0) { start = 0; warning = 'Ajustado al inicio del vídeo' }
      if (end <= start) end = Math.round((start + 0.1) * 10) / 10
    } else {
      if (start < 0) { start = 0; warning = 'Ajustado al inicio' }
    }
    if (warning) warnings.push(`${ev.code} @${ev.press_offset_s.toFixed(2)}s: ${warning}`)
    events.push({
      start,
      end,
      source: ev,
      code: ev.code,
      label: cfg?.label || ev.label,
      color: cfg?.color || ev.color,
      mode: cfg?.mode || ev.mode,
      detalle_values: ev.detalle_values,
      flagged: ev.flagged === true,
      warning,
    })
  }
  // de-dup warnings
  const uniq = Array.from(new Set(warnings))
  return { ok: true, events, warnings: uniq }
}

export function formatOffset(s: number): string {
  const sign = s < 0 ? '-' : ''
  const abs = Math.abs(s)
  const m = Math.floor(abs / 60)
  const sec = Math.floor(abs % 60)
  const ms = Math.round((abs - Math.floor(abs)) * 10)
  return `${sign}${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}.${ms}`
}
