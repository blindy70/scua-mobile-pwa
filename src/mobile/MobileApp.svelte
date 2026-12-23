<script lang="ts">
  import { onMount } from 'svelte'
  import ZonedButton from '../lib/components/ZonedButton.svelte'
  import type { DetalleDef, TagButton } from '../lib/types'
  import { computeZoneGrid, parseZoneNames } from '../lib/utils/detalleZones'
  import {
    makeId,
    parseMobileBotonera,
    type LiveLogEvent,
    type LiveLogFile,
    type LiveLogMode,
    type LiveLogSession,
    type MobileBotoneraButton,
    type MobileBotoneraFile,
  } from '../lib/utils/liveLog'

  const STORAGE_KEY = 'scua-mobile-live-v2'
  const LEGACY_KEY = 'scua-mobile-live-v1'
  const CELL = 80

  type Status = 'idle' | 'running' | 'ended'
  type View = 'botoneras' | 'proyectos' | 'registro'

  interface ActiveManual {
    press_offset_s: number
    press_epoch_ms: number
    detalle_values?: Record<string, string>
  }

  interface MobileProject {
    id: string
    name: string
    botonera_id: string
    created_at: string
    status: Status
    session: LiveLogSession | null
    events: LiveLogEvent[]
    active: Record<string, ActiveManual>
  }

  interface StoredState {
    botoneras: MobileBotoneraFile[]
    projects: MobileProject[]
    currentProjectId: string
  }

  let view = $state<View>('proyectos')
  let botoneras = $state<MobileBotoneraFile[]>([])
  let projects = $state<MobileProject[]>([])
  let currentProjectId = $state('')
  let botonera = $state<MobileBotoneraFile | null>(null)

  let status = $state<Status>('idle')
  let session = $state<LiveLogSession | null>(null)
  let events = $state<LiveLogEvent[]>([])
  let active = $state<Record<string, ActiveManual>>({})

  let newProjectName = $state('')
  let newProjectBotoneraId = $state('')
  let message = $state('')
  let nowS = $state(0)
  let botoneraInput: HTMLInputElement | undefined = $state()
  let boardEl = $state<HTMLElement | null>(null)
  let boardW = $state(640)
  let boardH = $state(400)
  let detailEditorOpen = $state(false)
  let toast = $state('')
  let toastTimer: ReturnType<typeof setTimeout> | undefined
  let startPerf = 0
  let startEpoch = 0
  let wakeLock: { release: () => Promise<void> } | null = null
  let ticker: number | undefined

  const detalleDefs = $derived.by<DetalleDef[]>(() => {
    const bot = botonera
    if (!bot) return []
    return bot.detalle_defs.map(d => ({
      id: d.id,
      botonera_id: d.botonera_id || bot.botonera.id,
      name: d.name,
      options: d.options,
    }))
  })
  const contentW = $derived(
    botonera ? Math.max(240, ...botonera.buttons.map(b => ((b.x ?? 0) + (b.width ?? 1)) * CELL)) : 240,
  )
  const contentH = $derived(
    botonera ? Math.max(160, ...botonera.buttons.map(b => ((b.y ?? 0) + (b.height ?? 1)) * CELL)) : 160,
  )
  const scaleX = $derived(contentW > 0 ? boardW / contentW : 1)
  const scaleY = $derived(contentH > 0 ? boardH / contentH : 1)
  const orderedButtons = $derived(
    botonera ? botonera.buttons.slice().sort((a, b) => (a.sort_order ?? 0) - (b.sort_order ?? 0)) : [],
  )
  const eventsWithDetalles = $derived(events.filter(ev => eventDefs(ev).length > 0).length)
  const favoriteCount = $derived(events.filter(ev => ev.flagged === true).length)
  const recentEvents = $derived(events.slice(-6).reverse())
  const reversedEvents = $derived(events.slice().reverse())
  const selectedProject = $derived(projects.find(p => p.id === currentProjectId) ?? null)

  $effect(() => {
    const el = boardEl
    if (!el) return
    const ro = new ResizeObserver(() => {
      boardW = el.clientWidth
      boardH = el.clientHeight
    })
    ro.observe(el)
    boardW = el.clientWidth
    boardH = el.clientHeight
    return () => ro.disconnect()
  })

  onMount(() => {
    loadStored()
    window.addEventListener('keydown', handleKeydown)
    ticker = window.setInterval(() => {
      if (status === 'running') nowS = (performance.now() - startPerf) / 1000
    }, 200)
    return () => {
      window.removeEventListener('keydown', handleKeydown)
      if (ticker !== undefined) window.clearInterval(ticker)
      if (toastTimer !== undefined) clearTimeout(toastTimer)
      void releaseWakeLock()
    }
  })

  function handleKeydown(e: KeyboardEvent) {
    if (view !== 'registro' || status !== 'running') return
    if (e.ctrlKey || e.metaKey || e.altKey) return
    if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLSelectElement) return
    const btn = orderedButtons.find(b => b.atajo === e.key)
    if (btn) {
      e.preventDefault()
      press(btn)
      return
    }
    for (const b of orderedButtons) {
      const grid = computeZoneGrid(asTagButton(b), detalleDefs)
      if (!grid) continue
      const atajos = parseZoneNames(b.detalle_atajos)
      const cell = grid.cells.find(c => atajos[c.key] === e.key)
      if (cell) {
        e.preventDefault()
        press(b, cell.values)
        return
      }
    }
  }

  function loadStored() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY)
      if (raw) {
        loadState(JSON.parse(raw) as StoredState)
        return
      }
      const legacy = localStorage.getItem(LEGACY_KEY)
      if (legacy) migrateLegacy(JSON.parse(legacy))
    } catch (e) {
      console.warn('No se pudo restaurar el estado local:', e)
    }
  }

  function loadState(data: StoredState) {
    const parsedBotoneras: MobileBotoneraFile[] = []
    for (const b of Array.isArray(data.botoneras) ? data.botoneras : []) {
      const parsed = parseMobileBotonera(b)
      if (parsed.ok) parsedBotoneras.push(parsed.value)
    }
    botoneras = parsedBotoneras
    projects = (Array.isArray(data.projects) ? data.projects : []).map(p => ({
      id: p.id || makeId(),
      name: p.name || 'Proyecto',
      botonera_id: p.botonera_id || '',
      created_at: p.created_at || new Date().toISOString(),
      status: p.status === 'running' || p.status === 'ended' ? p.status : 'idle',
      session: p.session ?? null,
      events: Array.isArray(p.events) ? p.events : [],
      active: p.active ?? {},
    }))
    currentProjectId = data.currentProjectId || ''
    if (!newProjectBotoneraId && botoneras.length > 0) newProjectBotoneraId = botoneras[0].botonera.id
    restoreCurrentProject()
  }

  function migrateLegacy(data: Record<string, unknown>) {
    // Migrate botonera
    const parsed = data.botonera ? parseMobileBotonera(data.botonera) : null
    botoneras = parsed && parsed.ok ? [parsed.value] : []
    if (botoneras.length > 0) newProjectBotoneraId = botoneras[0].botonera.id

    // Migrate projects: try to reconstruct from session/events/active if present
    const legacyEvents = Array.isArray(data.events) ? (data.events as LiveLogEvent[]) : []
    const legacySession = (data.session as LiveLogSession | null) ?? null
    const legacyActive = (data.active as Record<string, ActiveManual>) ?? {}
    const legacyStatus = data.status as Status | undefined

    // If there's a session or events, create a project from the legacy data
    if (legacySession || legacyEvents.length > 0) {
      const project: MobileProject = {
        id: legacySession?.id || makeId(),
        name: legacySession?.name || (legacyEvents.length > 0 ? 'Proyecto migrado' : 'Proyecto migrado'),
        botonera_id: botoneras[0]?.botonera.id ?? '',
        created_at: legacySession?.created_at || new Date().toISOString(),
        status: legacyStatus === 'running' || legacyStatus === 'ended' ? legacyStatus : 'idle',
        session: legacySession,
        events: legacyEvents,
        active: legacyActive,
      }
      projects = [project]
      currentProjectId = project.id
    } else if (projects.length === 0 && botoneras.length > 0) {
      // Fallback: create an empty project with the first botonera so the UI shows something
      const project: MobileProject = {
        id: makeId(),
        name: 'Proyecto migrado',
        botonera_id: botoneras[0].botonera.id,
        created_at: new Date().toISOString(),
        status: 'idle',
        session: null,
        events: [],
        active: {},
      }
      projects = [project]
      currentProjectId = project.id
    }
    restoreCurrentProject()
    persist()
  }

  function restoreCurrentProject() {
    const proj = projects.find(p => p.id === currentProjectId) ?? null
    if (!proj) {
      botonera = null
      status = 'idle'
      session = null
      events = []
      active = {}
      nowS = 0
      return
    }
    botonera = botoneras.find(b => b.botonera.id === proj.botonera_id) ?? null
    status = proj.status
    session = proj.session
    events = proj.events
    active = proj.active
    detailEditorOpen = false
    nowS = status === 'running' && session
      ? Math.max(0, (Date.now() - session.started_at_epoch_ms) / 1000)
      : session?.duration_s ?? 0
    if (status === 'running' && session) {
      startEpoch = session.started_at_epoch_ms
      startPerf = performance.now() - (Date.now() - startEpoch) / 1000
      void requestWakeLock()
    }
  }

  function persist() {
    const nextProjects = projects.map(p =>
      p.id === currentProjectId ? { ...p, status, session, events, active } : p,
    )
    projects = nextProjects
    try {
      const data: StoredState = { botoneras, projects, currentProjectId }
      localStorage.setItem(STORAGE_KEY, JSON.stringify(data))
    } catch (e) {
      console.warn('No se pudo guardar el estado local:', e)
    }
  }

  async function requestWakeLock() {
    try {
      const nav = navigator as Navigator & {
        wakeLock?: { request: (type: 'screen') => Promise<{ release: () => Promise<void> }> }
      }
      if (nav.wakeLock?.request) wakeLock = await nav.wakeLock.request('screen')
    } catch {
      // Wake Lock es opcional
    }
  }

  async function releaseWakeLock() {
    if (!wakeLock) return
    try {
      await wakeLock.release()
    } catch {
      // ignorar
    }
    wakeLock = null
  }

  async function importBotoneras(e: Event) {
    const input = e.currentTarget as HTMLInputElement
    const files = Array.from(input.files ?? [])
    if (files.length === 0) return
    const imported: MobileBotoneraFile[] = []
    const errors: string[] = []
    for (const file of files) {
      try {
        const parsed = parseMobileBotonera(JSON.parse(await file.text()))
        if (parsed.ok) imported.push(parsed.value)
        else errors.push(`${file.name}: ${parsed.error}`)
      } catch (err) {
        errors.push(`${file.name}: ${String(err)}`)
      }
    }
    if (imported.length > 0) {
      const next = [...botoneras]
      for (const bot of imported) {
        const idx = next.findIndex(b => b.botonera.id === bot.botonera.id)
        if (idx >= 0) next[idx] = bot
        else next.push(bot)
      }
      botoneras = next
      if (!newProjectBotoneraId) newProjectBotoneraId = imported[0].botonera.id
      // Si no hay proyectos, crear uno automáticamente con la botonera importada
      if (projects.length === 0) {
        const project: MobileProject = {
          id: makeId(),
          name: 'Nuevo proyecto',
          botonera_id: imported[0].botonera.id,
          created_at: new Date().toISOString(),
          status: 'idle',
          session: null,
          events: [],
          active: {},
        }
        projects = [project]
        currentProjectId = project.id
      }
      const total = imported.reduce((sum, b) => sum + b.buttons.length, 0)
      message = `${imported.length} botonera(s) importada(s), ${total} botones. ${errors.length ? `${errors.length} archivo(s) con errores.` : ''}`
    } else {
      message = errors.join(' · ') || 'No se importó ninguna botonera.'
    }
    persist()
    input.value = ''
  }

  function deleteBotonera(bot: MobileBotoneraFile) {
    // Ya no bloquea si hay proyectos asignados.
    // Al borrarse, los proyectos que la usan pierden la asignación (botonera_id queda vacío).
    botoneras = botoneras.filter(b => b.botonera.id !== bot.botonera.id)
    // Limpiar botonera_id en proyectos que usaban esta botonera
    projects = projects.map(p => {
      if (p.botonera_id === bot.botonera.id) {
        p = { ...p, botonera_id: '' }
      }
      return p
    })
    if (newProjectBotoneraId === bot.botonera.id) newProjectBotoneraId = botoneras[0]?.botonera.id ?? ''
    message = `Botonera "${bot.botonera.name}" borrada. Los proyectos asociados han perdido la botonera.`
    persist()
  }

  function deleteProject(id: string) {
    projects = projects.filter(p => p.id !== id)
    // If we deleted the current project, reset
    if (currentProjectId === id) {
      currentProjectId = ''
      status = 'idle'
      session = null
      events = []
      active = {}
    }
    message = `Proyecto "${projects.find(p => p.id === id)?.name ?? 'desconocido'}" borrado.`
    persist()
  }

  function botoneraName(id: string): string {
    return botoneras.find(b => b.botonera.id === id)?.botonera.name ?? 'Sin botonera'
  }

  function statusLabel(proj: MobileProject): string {
    if (proj.id === currentProjectId && status === 'running') return 'EN CURSO'
    if (proj.status === 'running') return 'EN CURSO'
    if (proj.status === 'ended') return 'FINALIZADA'
    return 'SIN INICIAR'
  }

  function createProject() {
    const name = newProjectName.trim()
    if (!name || !newProjectBotoneraId) return
    const bot = botoneras.find(b => b.botonera.id === newProjectBotoneraId) ?? null
    if (!bot) {
      message = 'Selecciona una botonera válida.'
      return
    }
    if (status === 'running' && !window.confirm('Hay una sesión en curso. ¿Descartarla y crear otro proyecto?')) return
    const project: MobileProject = {
      id: makeId(),
      name,
      botonera_id: bot.botonera.id,
      created_at: new Date().toISOString(),
      status: 'idle',
      session: null,
      events: [],
      active: {},
    }
    projects = [...projects, project]
    currentProjectId = project.id
    botonera = bot
    status = 'idle'
    session = null
    events = []
    active = {}
    nowS = 0
    detailEditorOpen = false
    view = 'registro'
    newProjectName = ''
    void releaseWakeLock()
    message = `Proyecto "${name}" creado. Pulsa «Iniciar registro» para empezar el contador.`
    persist()
  }

  function startProject(id: string) {
    const proj = projects.find(p => p.id === id) ?? null
    if (!proj) return
    const bot = botoneras.find(b => b.botonera.id === proj.botonera_id) ?? null
    if (!bot) {
      message = `El proyecto "${proj.name}" no tiene una botonera disponible.`
      return
    }
    if (proj.events.length > 0 && !window.confirm(`"${proj.name}" ya tiene ${proj.events.length} eventos. ¿Empezar una sesión nueva?`)) return
    currentProjectId = id
    botonera = bot
    session = {
      id: makeId(),
      name: proj.name,
      created_at: new Date().toISOString(),
      started_at_epoch_ms: Date.now(),
      ended_at_epoch_ms: 0,
      duration_s: 0,
    }
    startEpoch = session.started_at_epoch_ms
    startPerf = performance.now()
    events = []
    active = {}
    nowS = 0
    status = 'running'
    view = 'registro'
    detailEditorOpen = false
    message = `Proyecto "${proj.name}" iniciado.`
    void requestWakeLock()
    persist()
  }

  function openProject(id: string) {
    if (status === 'running' && currentProjectId !== id && !window.confirm('Hay una sesión en curso. ¿Abrir otro proyecto?')) return
    currentProjectId = id
    restoreCurrentProject()
    view = 'registro'
    message = ''
  }

  function addEvent(
    button: MobileBotoneraButton,
    press: number,
    release: number | null,
    epochPress: number,
    epochRelease?: number,
    detalleValues?: Record<string, string>,
  ) {
    const hasDetalles = !!detalleValues && Object.keys(detalleValues).length > 0
    const ev: LiveLogEvent = {
      id: makeId(),
      button_id: button.id,
      code: button.code,
      label: button.label,
      color: button.color,
      mode: button.mode,
      press_offset_s: Math.round(press * 1000) / 1000,
      release_offset_s: release === null ? null : Math.round(release * 1000) / 1000,
      press_epoch_ms: epochPress,
      release_epoch_ms: epochRelease,
      detalle_values: hasDetalles ? detalleValues : undefined,
      flagged: false,
    }
    events = [...events, ev]
  }

  function press(button: MobileBotoneraButton, detalleValues?: Record<string, string>) {
    if (view !== 'registro' || status !== 'running') return
    const t = (performance.now() - startPerf) / 1000
    const epoch = Date.now()
    const mode: LiveLogMode = button.mode
    if (mode === 'manual') {
      const open = active[button.code]
      if (open) {
        addEvent(button, open.press_offset_s, t, open.press_epoch_ms, epoch, open.detalle_values)
        const next = { ...active }
        delete next[button.code]
        active = next
      } else {
        active = {
          ...active,
          [button.code]: { press_offset_s: t, press_epoch_ms: epoch, detalle_values: detalleValues },
        }
      }
    } else {
      addEvent(button, t, t, epoch, epoch, detalleValues)
    }
    persist()
  }

  function endSession() {
    if (status !== 'running' || !session) return
    const t = (performance.now() - startPerf) / 1000
    for (const [code, open] of Object.entries(active)) {
      const btn = botonera?.buttons.find(b => b.code === code)
      if (btn) addEvent(btn, open.press_offset_s, t, open.press_epoch_ms, Date.now(), open.detalle_values)
    }
    active = {}
    session = { ...session, ended_at_epoch_ms: Date.now(), duration_s: Math.round(t * 1000) / 1000 }
    nowS = t
    status = 'ended'
    void releaseWakeLock()
    persist()
  }

  function resetCurrentProject() {
    if (!selectedProject) return
    if (status === 'running' && !window.confirm('Hay una sesión en curso. ¿Descartarla?')) return
    status = 'idle'
    session = null
    events = []
    active = {}
    nowS = 0
    detailEditorOpen = false
    message = ''
    persist()
  }

  function exportLog() {
    if (!botonera || !session || status !== 'ended') return
    const log: LiveLogFile = {
      format: 'scua-live-log',
      version: 1,
      exported_at: new Date().toISOString(),
      session,
      botonera: { id: botonera.botonera.id, name: botonera.botonera.name },
      events: events.slice().sort((a, b) => a.press_offset_s - b.press_offset_s),
    }
    const blob = new Blob([JSON.stringify(log, null, 2)], { type: 'application/json' })
    const url = URL.createObjectURL(blob)
    const a = document.createElement('a')
    const safe = (session.name || 'sesion').replace(/[^a-z0-9-_]+/gi, '-')
    a.href = url
    a.download = `scua-live-log-${safe}.json`
    document.body.appendChild(a)
    a.click()
    a.remove()
    URL.revokeObjectURL(url)
    const withDetalles = events.filter(ev => ev.detalle_values && Object.keys(ev.detalle_values).length > 0).length
    message = `Log exportado (${events.length} eventos, ${favoriteCount} favoritos, ${withDetalles} con detalles). Pásalo a SCUA en el escritorio.`
  }

  function showToast(text: string) {
    toast = text
    if (toastTimer !== undefined) clearTimeout(toastTimer)
    toastTimer = setTimeout(() => { toast = '' }, 1800)
  }

  function toggleFlag(ev: LiveLogEvent) {
    const flagged = ev.flagged !== true
    events = events.map(e => (e.id === ev.id ? { ...e, flagged } : e))
    persist()
    try { navigator.vibrate?.(15) } catch {}
    showToast(`${flagged ? '★' : '☆'} ${ev.code} ${flagged ? 'marcado como favorito' : 'quitado de favoritos'}`)
  }

  function asTagButton(b: MobileBotoneraButton): TagButton {
    return {
      id: b.id,
      botonera_id: botonera?.botonera.id ?? '',
      code: b.code,
      label: b.label,
      color: b.color,
      mode: b.mode,
      pre_seconds: b.pre_seconds,
      post_seconds: b.post_seconds,
      atajo: b.atajo ?? '',
      accion: b.accion ?? '',
      links: b.links ?? '[]',
      detalles: b.detalles ?? '[]',
      detalle_mode: b.detalle_mode ?? 'none',
      detalle_order: b.detalle_order ?? '',
      detalle_zone_names: b.detalle_zone_names ?? '{}',
      detalle_atajos: b.detalle_atajos ?? '{}',
      sort_order: b.sort_order,
      x: b.x,
      y: b.y,
      width: b.width,
      height: b.height,
    }
  }

  function detalleOptions(def: DetalleDef): string[] {
    try {
      const v = JSON.parse(def.options)
      return Array.isArray(v) ? v.filter(o => typeof o === 'string') : []
    } catch {
      return []
    }
  }

  function eventDefs(ev: LiveLogEvent): DetalleDef[] {
    const ids = new Set<string>()
    const btn = botonera?.buttons.find(b => b.code === ev.code)
    if (btn?.detalles) {
      try {
        const assigned = JSON.parse(btn.detalles)
        if (Array.isArray(assigned)) for (const id of assigned) if (typeof id === 'string') ids.add(id)
      } catch {
        // ignorar configuración inválida
      }
    }
    for (const id of Object.keys(ev.detalle_values ?? {})) ids.add(id)
    return detalleDefs.filter(d => ids.has(d.id))
  }

  function detalleSummary(ev: LiveLogEvent): string {
    const values = ev.detalle_values ?? {}
    const parts = detalleDefs
      .filter(d => values[d.id])
      .map(d => `${d.name}: ${values[d.id]}`)
    for (const [id, value] of Object.entries(values)) {
      if (!detalleDefs.some(d => d.id === id)) parts.push(`${id}: ${value}`)
    }
    return parts.join(' · ')
  }

  function setEventDetalle(ev: LiveLogEvent, defId: string, value: string | null) {
    const current: Record<string, string> = { ...(ev.detalle_values ?? {}) }
    if (value === null) delete current[defId]
    else current[defId] = value
    const next = Object.keys(current).length > 0 ? current : undefined
    events = events.map(e => (e.id === ev.id ? { ...e, detalle_values: next } : e))
    persist()
  }

  function fmtTime(s: number): string {
    const total = Math.max(0, Math.floor(s))
    const h = Math.floor(total / 3600)
    const m = Math.floor((total % 3600) / 60)
    const sec = total % 60
    return `${h > 0 ? `${String(h).padStart(2, '0')}:` : ''}${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
  }
</script>

<div class="app">
  <header class="topbar">
    <div class="brand">
      <span class="brand-mark">SCUA</span>
      <span class="brand-sub">REGISTRO EN DIRECTO</span>
    </div>
    <nav class="tabs" aria-label="Secciones">
      <button type="button" class:active={view === 'botoneras'} onclick={() => (view = 'botoneras')}>Botoneras</button>
      <button type="button" class:active={view === 'proyectos'} onclick={() => (view = 'proyectos')}>Proyectos</button>
      <button type="button" class:active={view === 'registro'} disabled={!currentProjectId} onclick={() => (view = 'registro')}>Registro</button>
    </nav>
    {#if view === 'registro'}
    <div class="status">
      {#if status === 'running'}
        <span class="live-dot"></span>
        <span class="timer">{fmtTime(nowS)}</span>
      {:else if status === 'ended'}
        <span class="timer">{fmtTime(session?.duration_s ?? 0)}</span>
        <span class="badge">FINALIZADA</span>
      {:else}
        <span class="badge muted">SIN SESIÓN</span>
      {/if}
    </div>
    {:else}
    <div class="status">
      <span class="badge muted">---</span>
    </div>
    {/if}
  </header>

  {#if toast}
    <div class="toast" role="status">{toast}</div>
  {/if}

  {#if message}
    <div class="message" role="status">{message}</div>
  {/if}

  <main class="content">
    {#if view === 'botoneras'}
      <section class="panel">
        <h1>Gestionar botoneras</h1>
        <p>Importa los JSON exportados desde SCUA (Botoneras → Móvil). Puedes tener varias y borrar las que no uses.</p>
        <input
          bind:this={botoneraInput}
          type="file"
          accept="application/json,.json"
          multiple
          onchange={importBotoneras}
          aria-label="Importar botoneras"
        />
      </section>

      <section class="panel list">
        <h2>Botoneras guardadas</h2>
        {#if botoneras.length === 0}
          <p class="empty">Todavía no hay botoneras importadas.</p>
        {:else}
          {#each botoneras as bot (bot.botonera.id)}
            {@const used = projects.filter(p => p.botonera_id === bot.botonera.id).length}
            <div class="list-row">
              <div>
                <strong>{bot.botonera.name}</strong>
                <span>{bot.buttons.length} botones · {bot.detalle_defs.length} detalles{used > 0 ? ` · ${used} proyecto(s)` : ''}</span>
              </div>
              <button type="button" onclick={() => deleteBotonera(bot)}>Borrar</button>
            </div>
          {/each}
        {/if}
      </section>
    {:else if view === 'proyectos'}
      <section class="panel">
        <h1>Crear proyecto</h1>
        <p>Elige un nombre y una botonera. Al pulsar <strong>Crear proyecto</strong> se abre el registro sin iniciar el contador; pulsa <strong>Iniciar registro</strong> cuando quieras empezar a registrar.</p>
        <label class="field">
          <span>Nombre del proyecto</span>
          <input bind:value={newProjectName} placeholder="Partido / sesión" />
        </label>
        <label class="field">
          <span>Botonera</span>
          <select bind:value={newProjectBotoneraId}>
            <option value="">— seleccionar —</option>
            {#each botoneras as bot (bot.botonera.id)}
              <option value={bot.botonera.id}>{bot.botonera.name}</option>
            {/each}
          </select>
        </label>
        <button
          class="btn primary"
          type="button"
          disabled={!newProjectName.trim() || !newProjectBotoneraId}
          onclick={createProject}
        >Crear proyecto</button>
        {#if botoneras.length === 0}
          <p class="hint">Primero importa una botonera en la sección “Botoneras”.</p>
        {/if}
      </section>

      <section class="panel list">
        <h2>Proyectos</h2>
        {#if projects.length === 0 && botoneras.length === 0}
          <p class="empty">No hay proyectos todavía. Importa una botonera en la sección “Botoneras” para empezar.</p>
        {:else if projects.length === 0}
          <!-- Projects are 0 but there are botoneras imported; show X-capable empty state with hint -->
          <p class="hint">No hay proyectos todavía. Las botoneras importadas estarán disponibles al crear un proyecto.</p>
          {#each botoneras as bot (bot.botonera.id)}
            <div class="list-row" style="margin-top: 8px; border-top: 1px solid #334155; padding-top: 8px;">
              <strong>{bot.botonera.name}</strong> · {bot.buttons.length} botones
            </div>
          {/each}
        {:else}
          {#each projects as proj (proj.id)}
            <div class="list-row">
              <div>
                <strong>{proj.name}</strong>
                <span>{botoneraName(proj.botonera_id)} · {proj.events.length} eventos · {statusLabel(proj)}</span>
              </div>
              <div class="row compact">
                <button type="button" disabled={!botoneras.some(b => b.botonera.id === proj.botonera_id)} onclick={() => openProject(proj.id)}>Abrir</button>
                <button class="primary" type="button" disabled={!botoneras.some(b => b.botonera.id === proj.botonera_id)} onclick={() => startProject(proj.id)}>
                  {proj.events.length > 0 || status === 'ended' ? 'Reiniciar' : 'Iniciar'}
                </button>
                <button class="ghost small" type="button" onclick={() => deleteProject(proj.id)} title="Eliminar proyecto">X</button>
              </div>
            </div>
          {/each}
        {/if}
      </section>
    {:else}
      {#if !botonera || !currentProjectId}
        <section class="setup">
          <h1>Sin proyecto activo</h1>
          <p>Crea un proyecto y asígnale una botonera para empezar a registrar.</p>
          <button class="btn primary" type="button" onclick={() => (view = 'proyectos')}>Ir a proyectos</button>
        </section>
      {:else}
        <section class="board" bind:this={boardEl}>
          <div class="board-inner" class:inactive={status !== 'running'}>
            {#each orderedButtons as button (button.id)}
              <ZonedButton
                btn={asTagButton(button)}
                detalleDefs={detalleDefs}
                x={(button.x ?? 0) * CELL * scaleX}
                y={(button.y ?? 0) * CELL * scaleY}
                w={(button.width ?? 1) * CELL * scaleX}
                h={(button.height ?? 1) * CELL * scaleY}
                recording={!!active[button.code]}
                onTag={(_, detalleValues) => press(button, detalleValues)}
                showLabel={true}
              />
            {/each}
          </div>
        </section>

        {#if status === 'running' && recentEvents.length > 0}
          <div class="recent-strip" aria-label="Eventos recientes">
            <span class="recent-label">Recientes<small>toca ★</small></span>
            <div class="recent-list">
              {#each recentEvents as ev (ev.id)}
                <button
                  class="recent-chip"
                  class:flagged={ev.flagged === true}
                  type="button"
                  title={ev.flagged ? `Quitar favorito: ${ev.code} ${fmtTime(ev.press_offset_s)}` : `Marcar favorito: ${ev.code} ${fmtTime(ev.press_offset_s)}`}
                  onclick={() => toggleFlag(ev)}
                >
                  <span class="recent-star">{ev.flagged ? '★' : '☆'}</span>
                  <strong>{ev.code}</strong>
                  <span class="recent-time">{fmtTime(ev.press_offset_s)}</span>
                </button>
              {/each}
            </div>
          </div>
        {/if}

        <footer class="controls">
          <div class="summary">
            <strong>{selectedProject?.name ?? ''}</strong> · {events.length} eventos
            {#if favoriteCount > 0}
              · <span class="fav-text">★ {favoriteCount}</span>
            {/if}
            {#if eventsWithDetalles > 0}
              · <span class="detail-text">{eventsWithDetalles} con detalles</span>
            {/if}
            {#if Object.keys(active).length > 0}
              · <span class="rec-text">{Object.keys(active).length} manual(es) abierto(s)</span>
            {/if}
          </div>
          <div class="footer-actions">
            {#if status === 'running' && events.length > 0}
              <button class="btn fav-last" type="button" onclick={() => toggleFlag(events[events.length - 1])}>★ Último</button>
            {/if}
            <button class="btn ghost" type="button" onclick={() => (detailEditorOpen = true)}>Eventos y detalles</button>
            {#if status === 'running'}
              <button class="btn danger" type="button" onclick={endSession}>Finalizar sesión</button>
            {:else if status === 'idle'}
              <button class="btn primary" type="button" onclick={() => startProject(currentProjectId)}>Iniciar registro</button>
              <button class="btn ghost" type="button" onclick={() => (view = 'proyectos')}>Proyectos</button>
            {:else}
              <button class="btn primary" type="button" disabled={status !== 'ended'} onclick={exportLog}>Exportar JSON</button>
              <button class="btn ghost" type="button" onclick={resetCurrentProject}>Descartar sesión</button>
              <button class="btn ghost" type="button" onclick={() => (view = 'proyectos')}>Proyectos</button>
            {/if}
          </div>
        </footer>
      {/if}
    {/if}
  </main>
</div>

{#if detailEditorOpen}
  <div
    class="sheet-backdrop"
    role="presentation"
    onmousedown={(e) => { if (e.target === e.currentTarget) detailEditorOpen = false }}
  >
    <div class="sheet" role="dialog" aria-modal="true" aria-label="Eventos y detalles" tabindex="-1" onmousedown={(e) => e.stopPropagation()}>
      <header class="sheet-header">
        <div>
          <h2>Eventos y detalles</h2>
          <p>Más recientes primero. Toca ★ para marcar favoritos; el tablero sigue activo arriba.</p>
        </div>
        <button class="sheet-close" type="button" onclick={() => (detailEditorOpen = false)} aria-label="Cerrar">×</button>
      </header>
      <div class="sheet-body">
        {#if reversedEvents.length === 0}
          <p class="empty">Todavía no hay eventos registrados.</p>
        {:else}
          {#each reversedEvents as ev (ev.id)}
            {@const defs = eventDefs(ev)}
            <div class="event-row">
              <div class="event-title">
                <button
                  class="star"
                  class:on={ev.flagged === true}
                  type="button"
                  aria-label={ev.flagged ? 'Quitar favorito' : 'Marcar favorito'}
                  onclick={() => toggleFlag(ev)}
                >{ev.flagged ? '★' : '☆'}</button>
                <strong>{ev.code}</strong>
                <span>{fmtTime(ev.press_offset_s)}</span>
                {#if detalleSummary(ev)}<em>{detalleSummary(ev)}</em>{/if}
              </div>
              {#if defs.length > 0}
                <div class="detalle-groups">
                  {#each defs as def (def.id)}
                    <div class="detalle-group">
                      <span class="detalle-name">{def.name}</span>
                      <div class="chips">
                        {#each detalleOptions(def) as opt}
                          <button
                            type="button"
                            class="chip"
                            class:selected={ev.detalle_values?.[def.id] === opt}
                            onclick={() => setEventDetalle(ev, def.id, opt)}
                          >{opt}</button>
                        {/each}
                        {#if ev.detalle_values?.[def.id]}
                          <button type="button" class="chip clear" onclick={() => setEventDetalle(ev, def.id, null)}>Quitar</button>
                        {/if}
                      </div>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/each}
        {/if}
      </div>
      <footer class="sheet-footer">
        <button class="btn primary" type="button" onclick={() => (detailEditorOpen = false)}>Hecho</button>
      </footer>
    </div>
  </div>
{/if}

<style>
  .app { height: 100%; display: flex; flex-direction: column; background: #0b1220; color: #f8fafc; }
  .topbar { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 8px 14px; background: #111827; border-bottom: 1px solid #1f2937; flex-wrap: wrap; }
  .brand { display: flex; align-items: baseline; gap: 10px; }
  .brand-mark { font-weight: 800; letter-spacing: 0.08em; color: #f87171; }
  .brand-sub { font-size: 11px; color: #94a3b8; letter-spacing: 0.14em; }
  .tabs { display: flex; gap: 4px; }
  .tabs button { border: 0; border-radius: 6px; background: #1e293b; color: #94a3b8; padding: 6px 10px; font-size: 12px; }
  .tabs button.active { background: #1d4ed8; color: #fff; }
  .tabs button:disabled { opacity: 0.4; }
  .status { display: flex; align-items: center; gap: 8px; }
  .live-dot { width: 10px; height: 10px; border-radius: 50%; background: #ef4444; box-shadow: 0 0 0 4px rgba(239,68,68,0.18); animation: pulse 1s infinite; }
  .timer { font-variant-numeric: tabular-nums; font-size: 20px; font-weight: 700; }
  .badge { font-size: 11px; padding: 3px 7px; border-radius: 999px; background: #1e293b; color: #cbd5e1; }
  .badge.muted { color: #64748b; }
  .message { margin: 8px 14px 0; padding: 8px 10px; border-radius: 8px; background: #1e293b; color: #dbeafe; font-size: 13px; }
  .toast { position: fixed; top: 10px; right: 12px; z-index: 400; padding: 8px 12px; border-radius: 8px; background: #14213d; border: 1px solid #eab308; color: #fef9c3; font-size: 13px; font-weight: 600; box-shadow: 0 6px 20px rgba(0, 0, 0, 0.45); pointer-events: none; }
  .content { flex: 1; min-height: 0; display: flex; flex-direction: column; padding: 10px; gap: 10px; overflow-y: auto; overflow-x: hidden; }
  .panel { border: 1px solid #1f2937; border-radius: 10px; background: rgba(15, 23, 42, 0.55); padding: 12px; display: flex; flex-direction: column; gap: 10px; }
  .panel h1 { margin: 0; font-size: 20px; }
  .panel h2 { margin: 0; font-size: 15px; color: #93c5fd; }
  .panel p { margin: 0; color: #94a3b8; font-size: 13px; }
  .panel input[type='file'] { color: #cbd5e1; font-size: 12px; }
  .panel select { padding: 9px 10px; border-radius: 8px; border: 1px solid #334155; background: #0f172a; color: #f8fafc; }
  .list { overflow-y: auto; }
  .list-row { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 8px 10px; border: 1px solid #243244; border-radius: 8px; background: #111827; }
  .list-row div { display: flex; flex-direction: column; gap: 2px; }
  .list-row strong { font-size: 13px; }
  .list-row span { color: #94a3b8; font-size: 11px; }
  .list-row button, .row button { border: 1px solid #334155; background: #1e293b; color: #e2e8f0; border-radius: 6px; padding: 7px 10px; font-size: 12px; }
  .list-row button.primary, .row button.primary { background: #b91c1c; border-color: #dc2626; color: #fff; }
  .list-row button:disabled, .row button:disabled { opacity: 0.45; }
  .setup { max-width: 560px; margin: auto; text-align: center; display: flex; flex-direction: column; gap: 12px; }
  .setup h1 { margin: 0; font-size: 24px; }
  .setup p { margin: 0; color: #94a3b8; }
  .field { display: flex; flex-direction: column; gap: 6px; text-align: left; font-size: 13px; color: #94a3b8; }
  .field input { padding: 10px 12px; border-radius: 8px; border: 1px solid #334155; background: #0f172a; color: #f8fafc; }
  .row { display: flex; gap: 8px; justify-content: center; flex-wrap: wrap; }
  .row.compact { justify-content: flex-end; }
  .board { flex: 1; min-height: 0; position: relative; overflow: hidden; border-radius: 10px; background: rgba(15, 23, 42, 0.55); }
  .board-inner { position: absolute; inset: 0; }
  .board-inner.inactive { pointer-events: none; opacity: 0.75; }
  .controls { display: flex; align-items: center; justify-content: space-between; gap: 10px; padding: 6px 2px calc(8px + env(safe-area-inset-bottom, 0px) + 44px); flex-wrap: wrap; }
  .summary { color: #cbd5e1; font-size: 14px; }
  .rec-text { color: #facc15; }
  .fav-text { color: #fde68a; }
  .detail-text { color: #c4b5fd; }
  .footer-actions { display: flex; gap: 8px; flex-wrap: wrap; }
  .btn { border: 0; border-radius: 8px; padding: 10px 16px; font-weight: 700; color: #fff; }
  .btn.primary { background: #dc2626; }
  .btn.danger { background: #7f1d1d; }
  .btn.ghost { background: #1e293b; color: #cbd5e1; }
  .btn.fav-last { background: #a16207; color: #fef9c3; }
  .btn:disabled { opacity: 0.45; cursor: not-allowed; }
  .recent-strip { display: flex; align-items: center; gap: 8px; min-width: 0; }
  .recent-label { font-size: 11px; font-weight: 700; color: #94a3b8; white-space: nowrap; }
  .recent-label small { display: block; font-size: 10px; font-weight: 400; color: #64748b; }
  .recent-list { display: flex; gap: 6px; overflow-x: auto; flex: 1; min-width: 0; padding: 2px 0; }
  .recent-chip { display: inline-flex; align-items: center; gap: 5px; flex: 0 0 auto; min-height: 40px; padding: 0 10px; border: 1px solid #334155; border-radius: 8px; background: #111827; color: #e2e8f0; font-size: 12px; cursor: pointer; }
  .recent-chip.flagged { border-color: #eab308; background: #2a2209; }
  .recent-star { font-size: 18px; line-height: 1; color: #64748b; }
  .recent-chip.flagged .recent-star { color: #facc15; }
  .recent-time { color: #94a3b8; font-variant-numeric: tabular-nums; font-size: 11px; }
  .hint { color: #64748b; font-size: 12px; }
  .sheet-backdrop { position: fixed; inset: 0; z-index: 300; background: transparent; display: flex; align-items: flex-end; justify-content: center; padding: 0; pointer-events: none; }
  .sheet { width: 100%; max-height: 52vh; display: flex; flex-direction: column; background: #0f172a; color: #e2e8f0; border: 1px solid #334155; border-bottom: 0; border-radius: 14px 14px 0 0; box-shadow: 0 -10px 30px rgba(0, 0, 0, 0.6); overflow: hidden; pointer-events: auto; }
  .sheet-header { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; padding: 12px 16px; background: #111827; border-bottom: 1px solid #1f2937; }
  .sheet-header h2 { margin: 0 0 2px; font-size: 18px; }
  .sheet-header p { margin: 0; color: #94a3b8; font-size: 12px; }
  .sheet-close { border: 0; background: transparent; color: #94a3b8; font-size: 26px; line-height: 1; }
  .sheet-body { overflow-y: auto; padding: 10px 14px; display: flex; flex-direction: column; gap: 8px; }
  .empty { color: #94a3b8; text-align: center; padding: 20px 0; }
  .event-row { border: 1px solid #243244; border-radius: 8px; padding: 8px 10px; background: #111827; }
  .event-title { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; font-size: 13px; }
  .event-title strong { color: #f8fafc; }
  .event-title span { color: #64748b; font-variant-numeric: tabular-nums; }
  .event-title em { color: #c4b5fd; font-size: 11px; font-style: normal; }
  .star { display: inline-flex; align-items: center; justify-content: center; min-width: 44px; min-height: 44px; border: 0; border-radius: 8px; background: transparent; color: #64748b; font-size: 22px; line-height: 1; cursor: pointer; }
  .star:hover { background: #1e293b; }
  .star.on { color: #facc15; }
  .detalle-groups { display: flex; flex-direction: column; gap: 6px; margin-top: 6px; }
  .detalle-group { display: flex; align-items: flex-start; gap: 8px; flex-wrap: wrap; }
  .detalle-name { min-width: 90px; padding-top: 5px; color: #93c5fd; font-size: 11px; font-weight: 700; }
  .chips { display: flex; gap: 5px; flex-wrap: wrap; }
  .chip { border: 1px solid #334155; background: #1e293b; color: #cbd5e1; border-radius: 999px; padding: 4px 9px; font-size: 11px; }
  .chip.selected { background: #6d28d9; border-color: #8b5cf6; color: #fff; }
  .chip.clear { background: transparent; border-color: #7f1d1d; color: #fca5a5; }
  .sheet-footer { display: flex; justify-content: flex-end; padding: 10px 16px; background: #111827; border-top: 1px solid #1f2937; }
  @keyframes pulse { 50% { opacity: 0.35; } }
</style>
