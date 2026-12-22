<script lang="ts">
  import { onMount, onDestroy, untrack } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { open, confirm, save } from '@tauri-apps/plugin-dialog'
  import Timeline from './Timeline.svelte'
  import { events, addEvent, selectedFilters, toggleFilter, showFavoritesOnly, clearEventFilters } from '../stores/eventStore'
  import { currentProject, projects } from '../stores/projectStore'
  import type { Project, TagEvent, TagButton, Botonera, DetalleDef } from '../types'
  import { selectedBotoneraId, botoneras, currentBotoneraButtons } from '../stores/botoneraStore'
  import { videoPath, currentTime, isPlaying } from '../stores/videoStore'
  import { getMediaTime } from '../stores/mediaClock'
  import { selectedEventIds } from '../stores/eventStore'
  import { get } from 'svelte/store'
  import { emit, listen } from '@tauri-apps/api/event'
  import { setupSyncInitResponder, emitReady, setupBackgroundFlush, closeWindowsMarked, markAllAnalysisClosing, captureWindowRects, applyWindowRect, defaultWindowRect, ANALYSIS_WINDOWS, setupAnalysisWindowGroup, suspendGroupManagement } from '../stores/windowMonitor'
  import { layoutProfiles, saveProfile, updateProfileRects, deleteProfile, setLastUsedId, getProfile, type LayoutProfile, PROFILE_LABELS } from '../stores/layoutProfiles'
  import { timelineZoom, zoomForProject, saveZoomForProject } from '../stores/timelineStore'
  import { saveEvent, saveProject as persistSaveProject, deleteProjectPersist, flushQueue } from '../stores/persistence'
  import SaveErrorBadge from './SaveErrorBadge.svelte'
  import { WebviewWindow, getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
  import { LogicalSize, LogicalPosition } from '@tauri-apps/api/dpi'
  import { isLive, liveRecordingActive, liveSession, persistLiveSession, loadPersistedLiveSession, clearPersistedLiveSession, type LiveSessionConfig } from '../stores/liveStore'
  import { pickMimeType } from '../services/liveCapture'
  import { publish, EVT_APP_QUIT, EVT_LIVE_FINALIZE, EVT_LIVE_DISCARD, EVT_LIVE_NUDGE, EVT_LIVE_FINALIZED } from '../stores/syncBus'
  import { hasFullAccess } from '../stores/licenseStore'
  import HelpModal from './HelpModal.svelte'
  import VideoRelinkModal from './VideoRelinkModal.svelte'

  let showFilters = $state(false)
  let showNewProject = $state(false)
  let showOpenProjectDialog = $state(false)
  let errorMsg = $state('')
  let savedFeedback = $state(false)
  let showHelp = $state(false)
  let relinkMissingPath = $state('')
  let layoutMenuOpen = $state(false)
  let showSaveLayout = $state(false)
  let newLayoutName = $state('')
  let saveLayoutWarning = $state('')
  let layoutMenuEl = $state<HTMLDivElement | null>(null)
  let selectedLayoutId = $state(readSelectedLayoutId())
  let resumePos = $state<number | null>(null)

  let newProjectName = $state('')
  let newProjectSeason = $state('')
  let newProjectComments = $state('')
  let newProjectHomeTeam = $state('')
  let newProjectAwayTeam = $state('')
  let newProjectMatchDate = $state('')
  let newProjectResult = $state('')
  let newProjectCompetition = $state('')
  let newProjectMatchday = $state('')

  function newProjectExtraFields() {
    return {
      home_team: newProjectHomeTeam.trim() || undefined,
      away_team: newProjectAwayTeam.trim() || undefined,
      match_date: newProjectMatchDate || undefined,
      result: newProjectResult.trim() || undefined,
      competition: newProjectCompetition.trim() || undefined,
      matchday: newProjectMatchday.trim() || undefined,
    }
  }

  function resetNewProjectForm() {
    newProjectName = ''
    newProjectSeason = ''
    newProjectComments = ''
    newProjectHomeTeam = ''
    newProjectAwayTeam = ''
    newProjectMatchDate = ''
    newProjectResult = ''
    newProjectCompetition = ''
    newProjectMatchday = ''
  }

  let dialogGeometry: { width: number; height: number; x: number; y: number } | null = null

  async function expandForNewProjectDialog() {
    const win = getCurrentWebviewWindow()
    try {
      if (!dialogGeometry) {
        const scale = await win.scaleFactor()
        const size = await win.innerSize()
        const pos = await win.outerPosition()
        const logicalPos = pos.toLogical(scale)
        dialogGeometry = { width: size.width / scale, height: size.height / scale, x: logicalPos.x, y: logicalPos.y }
      }
      await win.setSize(new LogicalSize(620, 900))
      await win.center()
    } catch (e) {
      console.error('No se pudo ampliar la ventana para el diálogo:', e)
    }
  }

  async function restoreAfterNewProjectDialog() {
    if (!dialogGeometry) return
    const g = dialogGeometry
    dialogGeometry = null
    try {
      const win = getCurrentWebviewWindow()
      await win.setSize(new LogicalSize(g.width, g.height))
      await win.setPosition(new LogicalPosition(g.x, g.y))
    } catch (e) {
      console.error('No se pudo restaurar el tamaño de la ventana:', e)
    }
  }

  $effect(() => {
    if (showNewProject) void expandForNewProjectDialog()
    else void restoreAfterNewProjectDialog()
  })

  $effect(() => {
    if (resumePos === null) return
    const win = getCurrentWebviewWindow()
    try { void win.unminimize() } catch (e) { console.error('unminimize error:', e) }
    try { void win.show() } catch (e) { console.error('show error:', e) }
    try { void win.setFocus() } catch (e) { console.error('focus error:', e) }
  })

  // --- Directo (cámara) ---
  const LIVE_PRESETS: Record<string, { width: number; height: number; fps: number; bps: number; label: string }> = {
    '720p25': { width: 1280, height: 720, fps: 25, bps: 6_000_000, label: '720p · 25 fps · ~2,7 GB/90 min' },
    '1080p25': { width: 1920, height: 1080, fps: 25, bps: 10_000_000, label: '1080p · 25 fps · ~4,5 GB/90 min' },
    '1080p50': { width: 1920, height: 1080, fps: 50, bps: 14_000_000, label: '1080p · 50 fps · ~6,3 GB/90 min' },
  }
  const MIN_FREE_BYTES = 8 * 1024 * 1024 * 1024
  let newProjectSource = $state<'file' | 'live'>('file')
  let liveVideoDevices = $state<MediaDeviceInfo[]>([])
  let liveAudioDevices = $state<MediaDeviceInfo[]>([])
  let selectedVideoDevice = $state('')
  let selectedAudioDevice = $state('')
  let livePreset = $state<keyof typeof LIVE_PRESETS>('1080p25')
  let liveDetecting = $state(false)
  let liveStartError = $state('')
  let closingPanel = false
  let storageFreeBytes = $state<number | null>(null)
  let finalizingLive = $state(false)
  let finalizeStatus = $state('')
  let showConfigureLive = $state(false)
  let configureLiveError = $state('')

  let projectList = $state<Project[]>([])
  let currentProj = $state<Project | null>(null)
  let detalleDefs = $state<DetalleDef[]>([])

  let hasPersistedLiveSession = $derived.by(() => {
    if (!currentProj || currentProj.source_type !== 'live') return false
    return !!($liveSession && $liveSession.projectId === currentProj.id)
  })

  let cleanups: (() => void)[] = []
  let activeRecordings = $state<Map<string, number>>(new Map())
  let pendingManualDetalles = $state<Map<string, Record<string, string>>>(new Map())
  let manualOrigin = $state<Map<string, { action: string; detallesJson?: string }>>(new Map())
  let recordingStateLoaded = false

  const LS_RECORDINGS = 'scua:recordings'
  const LS_PENDING_DETALLES = 'scua:pending-detalles'
  const LS_MANUAL_ORIGIN = 'scua:manual-origin'

  function persistRecordingState() {
    try {
      sessionStorage.setItem(LS_RECORDINGS, JSON.stringify([...activeRecordings]))
      sessionStorage.setItem(LS_PENDING_DETALLES, JSON.stringify([...pendingManualDetalles]))
      sessionStorage.setItem(LS_MANUAL_ORIGIN, JSON.stringify([...manualOrigin]))
    } catch {}
  }

  function restoreRecordingState() {
    try {
      const rec = sessionStorage.getItem(LS_RECORDINGS)
      if (rec) activeRecordings = new Map(JSON.parse(rec))
      const pend = sessionStorage.getItem(LS_PENDING_DETALLES)
      if (pend) pendingManualDetalles = new Map(JSON.parse(pend))
      const orig = sessionStorage.getItem(LS_MANUAL_ORIGIN)
      if (orig) manualOrigin = new Map(JSON.parse(orig))
    } catch {
      activeRecordings = new Map()
      pendingManualDetalles = new Map()
      manualOrigin = new Map()
    }
    recordingStateLoaded = true
  }

  function clearRecordingState() {
    try {
      sessionStorage.removeItem(LS_RECORDINGS)
      sessionStorage.removeItem(LS_PENDING_DETALLES)
      sessionStorage.removeItem(LS_MANUAL_ORIGIN)
    } catch {}
  }

  async function selectBotonera(id: string) {
    selectedBotoneraId.set(id)
    currentProj = currentProj ? { ...currentProj, botonera_id: id } : null
    try {
      const [btns, defs] = await Promise.all([
        invoke<TagButton[]>('get_buttons', { botoneraId: id }),
        invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: id }),
      ])
      currentBotoneraButtons.set(btns)
      detalleDefs = defs
    } catch {
      currentBotoneraButtons.set([])
      detalleDefs = []
    }
    activeRecordings = new Map()
    emitBotoneraInit()
  }

  function emitBotoneraInit() {
    emit('botonera:init', {
      buttons: get(currentBotoneraButtons),
      activeRecordings: Object.fromEntries(activeRecordings),
    })
  }

  // Push recording state to botonera window and persist it for reload resilience
  $effect(() => {
    const rec = JSON.stringify([...activeRecordings])
    const pend = JSON.stringify([...pendingManualDetalles])
    const orig = JSON.stringify([...manualOrigin])
    rec; pend; orig
    if (!recordingStateLoaded) return
    untrack(() => {
      emit('botonera:recording', { activeRecordings: Object.fromEntries(activeRecordings) })
      persistRecordingState()
    })
  })

  async function handleTag(btn: TagButton, detalleValues?: Record<string, string>, fromLink?: boolean, origin?: { action: string; detalles?: Record<string, string> }, atTime?: number) {
    const proj = get(currentProject)
    if (!proj || !get(videoPath)) return
    if (!get(hasFullAccess)) return

    // Un clic (y todos sus botones enlazados) comparte un único instante:
    // el capturado en la ventana de origen al producirse la pulsación.
    const tagTime = atTime ?? getMediaTime()

    if (btn.mode === 'manual') {
      const existing = activeRecordings.get(btn.code)
      if (existing !== undefined) {
        const end = tagTime
        const pending = pendingManualDetalles.get(btn.code)
        const recOrigin = manualOrigin.get(btn.code)
        const endOrigin = fromLink ? origin : undefined
        const startAdj = Math.max(0, existing - btn.pre_seconds)
        const event: TagEvent = {
          id: crypto.randomUUID(),
          project_id: proj.id,
          code: btn.code,
          label: btn.label || btn.code,
          color: btn.color,
          mode: btn.mode,
          start_time: startAdj,
          end_time: Math.max(startAdj + 0.5, end + btn.post_seconds),
          created_at: new Date().toISOString(),
          detalle_values: pending ? JSON.stringify(pending) : undefined,
          start_action: recOrigin?.action ?? 'manual',
          start_detalles: recOrigin?.detallesJson,
          end_action: endOrigin?.action ?? 'manual',
          end_detalles: endOrigin?.detalles ? JSON.stringify(endOrigin.detalles) : undefined,
        }
        activeRecordings.delete(btn.code)
        activeRecordings = new Map(activeRecordings)
        pendingManualDetalles.delete(btn.code)
        pendingManualDetalles = new Map(pendingManualDetalles)
        manualOrigin.delete(btn.code)
        manualOrigin = new Map(manualOrigin)
        addEvent(event)
        saveEvent(event)
      } else {
        activeRecordings.set(btn.code, tagTime)
        activeRecordings = new Map(activeRecordings)
        if (detalleValues) {
          pendingManualDetalles.set(btn.code, detalleValues)
          pendingManualDetalles = new Map(pendingManualDetalles)
        }
        const startOrigin = fromLink ? origin : undefined
        manualOrigin.set(btn.code, { action: startOrigin?.action ?? 'manual', detallesJson: startOrigin?.detalles ? JSON.stringify(startOrigin.detalles) : undefined })
        manualOrigin = new Map(manualOrigin)
      }
      if (!fromLink) triggerLinks(btn, detalleValues, tagTime)
      if (!get(isPlaying)) isPlaying.set(true)
      return
    }

    if (btn.mode === 'etiqueta') {
      const t = tagTime
      const event: TagEvent = {
        id: crypto.randomUUID(),
        project_id: proj.id,
        code: btn.code,
        label: btn.label || btn.code,
        color: btn.color,
        mode: btn.mode,
        start_time: t,
        end_time: t + 0.5,
        created_at: new Date().toISOString(),
        detalle_values: detalleValues ? JSON.stringify(detalleValues) : undefined,
      }
      addEvent(event)
      saveEvent(event)
      if (!fromLink) triggerLinks(btn, detalleValues, tagTime)
      if (!get(isPlaying)) isPlaying.set(true)
      return
    }

    const now = tagTime
    const start = Math.max(0, now - btn.pre_seconds)
    const end = Math.max(start + 0.5, now + btn.post_seconds)
    const event: TagEvent = {
      id: crypto.randomUUID(),
      project_id: proj.id,
      code: btn.code,
      label: btn.label || btn.code,
      color: btn.color,
      mode: btn.mode,
      start_time: start,
      end_time: end,
      created_at: new Date().toISOString(),
      detalle_values: detalleValues ? JSON.stringify(detalleValues) : undefined,
    }
    addEvent(event)
    saveEvent(event)
    if (!fromLink) triggerLinks(btn, detalleValues, tagTime)
    if (!get(isPlaying)) isPlaying.set(true)
  }

  function triggerLinks(btn: TagButton, detalleValues?: Record<string, string>, tagTime: number = getMediaTime()) {
    let linkIds: string[]
    try { linkIds = JSON.parse(btn.links) } catch { return }
    const btns = get(currentBotoneraButtons)
    const origin = { action: btn.accion ?? '', detalles: detalleValues }
    for (const id of linkIds) {
      const target = btns.find(b => b.id === id)
      // Se reutiliza el instante de la pulsación original para que el evento
      // enlazado no se registre más tarde por el recorrido entre ventanas.
      if (target) handleTag(target, undefined, true, origin, tagTime)
    }
  }

  async function openSubWindows() {
    const wins = [
      { label: 'visor', title: 'Visor', url: '/', w: 960, h: 740, x: 320, y: 0, decorations: false, transparent: false },
      { label: 'eventos', title: 'Eventos', url: '/', w: 320, h: 740, x: 0, y: 0, decorations: true, transparent: false },
      { label: 'botonera', title: 'Botonera', url: '/', w: 480, h: 400, x: 100, y: 100, decorations: true, transparent: true },
    ]
    const selected = getProfile(getSelectedLayoutId() ?? '')
    const existing = await Promise.all(wins.map(w => WebviewWindow.getByLabel(w.label).catch(() => null)))
    wins.forEach((cfg, i) => {
      if (existing[i]) return
      const rect = selected?.windows.find(r => r.label === cfg.label) ?? defaultWindowRect(cfg.label)
      try {
        new WebviewWindow(cfg.label, {
          url: cfg.url,
          title: cfg.title,
          width: rect?.w ?? cfg.w,
          height: rect?.h ?? cfg.h,
          x: rect?.x ?? cfg.x,
          y: rect?.y ?? cfg.y,
          decorations: cfg.decorations,
          resizable: true,
          transparent: cfg.transparent,
          visible: false,
        })
      } catch (e) {
        console.error(`Failed to open window ${cfg.label}:`, e)
      }
    })
    // Aplicar geometría del perfil a todas las ventanas, incluida la de control
    if (selected) {
      for (const r of selected.windows) {
        if (r.label === 'visor' || r.label === 'eventos' || r.label === 'botonera' || r.label === 'panel-control') {
          void applyWindowRect(r.label, r)
        }
      }
    }
  }

  function getSelectedLayoutId(): string {
    return readSelectedLayoutId()
  }

  function readSelectedLayoutId(): string {
    try { return localStorage.getItem('scua:selected-layout') ?? '' } catch { return '' }
  }

  function selectLayoutId(id: string) {
    selectedLayoutId = id
    setLastUsedId(id)
  }

  function applyLayoutInPlace(profile: LayoutProfile) {
    for (const r of profile.windows) {
      void applyWindowRect(r.label, r)
    }
    selectLayoutId(profile.id)
    if (profile.zoom !== undefined && profile.zoom >= 1) {
      timelineZoom.set(profile.zoom)
    }
  }

  async function applyDefaultLayout() {
    selectLayoutId('')
    for (const cfg of ANALYSIS_WINDOWS) {
      const rect = defaultWindowRect(cfg.label)
      if (rect) await applyWindowRect(cfg.label, rect)
    }
    layoutMenuOpen = false
  }

  async function handleSaveLayout() {
    if (!newLayoutName.trim()) return
    if (showNewProject || showConfigureLive) {
      saveLayoutWarning = 'Cierra el diálogo de nuevo proyecto o grabación antes de guardar, para no capturar el tamaño temporal de la ventana.'
      return
    }
    saveLayoutWarning = ''
    const rects = await captureWindowRects(PROFILE_LABELS)
    const profile = saveProfile(newLayoutName.trim(), rects, get(timelineZoom))
    selectLayoutId(profile.id)
    newLayoutName = ''
    showSaveLayout = false
    layoutMenuOpen = false
  }

  function handleDeleteLayout(id: string) {
    deleteProfile(id)
    selectedLayoutId = readSelectedLayoutId()
  }

  async function handleUpdateLayout(id: string) {
    const profile = getProfile(id)
    if (!profile) return
    const ok = await confirm(`¿Actualizar la disposición "${profile.name}" con la configuración actual (tamaños de ventana y zoom)?`, { title: 'Actualizar disposición', kind: 'warning' })
    if (!ok) return
    const rects = await captureWindowRects(PROFILE_LABELS)
    const updated = updateProfileRects(id, rects, get(timelineZoom))
    if (updated) selectLayoutId(updated.id)
    layoutMenuOpen = false
    saveLayoutWarning = ''
  }

  async function closeSubWindows() {
    await closeWindowsMarked(['visor', 'eventos', 'botonera'])
  }

  function setupPanelQuitHandler() {
    const win = getCurrentWebviewWindow()
    let allowClose = false
    win.onCloseRequested(async (e) => {
      if (allowClose) return
      e.preventDefault()
      if (closingPanel) return
      closingPanel = true
      const releaseGroup = suspendGroupManagement()
      try {
        if (!(await resolveActiveLiveOnExit())) {
          closingPanel = false
          return
        }
        markAllAnalysisClosing()
        saveSessionPosition()
        try { await flushQueue(4000) } catch {}
        try { await publish(EVT_APP_QUIT, {}) } catch {}
        allowClose = true
        await win.close()
      } catch {
        allowClose = false
        closingPanel = false
      } finally {
        if (!allowClose) releaseGroup()
      }
    })
  }

  async function resolveActiveLiveOnExit(): Promise<boolean> {
    const proj = currentProj
    if (!proj || proj.source_type !== 'live' || !get(liveRecordingActive)) return true
    const releaseGroup = suspendGroupManagement()
    try {
      const wantFinalize = await confirm(
        'Hay una grabaci?n en directo activa.\n\n?Quieres FINALIZARLA antes de salir?\n(Aceptar = guardar el v?deo ? Cancelar = ver otras opciones)',
        { title: 'Grabaci?n en directo', kind: 'warning' },
      )
      if (wantFinalize) {
        await finishLive(true)
        return true
      }
      const wantDiscard = await confirm('?Descartar la grabaci?n y salir? El v?deo se perder?.', { title: 'Grabaci?n en directo', kind: 'warning' })
      if (wantDiscard) {
        await discardLive(true)
        return true
      }
      return false
    } finally {
      releaseGroup()
    }
  }

  async function detectLiveDevices() {
    liveDetecting = true
    liveStartError = ''
    try {
      let tempStream: MediaStream | null = null
      try { tempStream = await navigator.mediaDevices.getUserMedia({ video: true, audio: true }) }
      catch { try { tempStream = await navigator.mediaDevices.getUserMedia({ video: true }) } catch {} }
      const devices = await navigator.mediaDevices.enumerateDevices()
      liveVideoDevices = devices.filter(d => d.kind === 'videoinput')
      liveAudioDevices = devices.filter(d => d.kind === 'audioinput')
      if (!selectedVideoDevice && liveVideoDevices.length > 0) selectedVideoDevice = liveVideoDevices[0].deviceId
      for (const t of tempStream?.getTracks() ?? []) t.stop()
    } catch (e) {
      liveStartError = `No se pudieron detectar dispositivos de captura: ${e}`
    } finally {
      liveDetecting = false
    }
  }

  async function updateStorageInfo() {
    try {
      const est = await navigator.storage.estimate()
      storageFreeBytes = est.quota != null && est.usage != null ? est.quota - est.usage : null
    } catch { storageFreeBytes = null }
  }

  async function startLiveProject() {
    liveStartError = ''
    const name = newProjectName.trim()
    if (!name) { liveStartError = 'Introduce un nombre para el proyecto.'; return }
    if (!selectedVideoDevice) { liveStartError = 'Selecciona una cámara o capturadora.'; return }
    liveDetecting = true
    try {
      const { mimeType, ext } = pickMimeType()
      const projectId = crypto.randomUUID()
      const dir = await invoke<string>('get_live_dir', { projectId })
      const preset = LIVE_PRESETS[livePreset]
      const deviceLabel = liveVideoDevices.find(d => d.deviceId === selectedVideoDevice)?.label || 'Cámara'
      persistLiveSession({
        projectId,
        projectName: name,
        deviceId: selectedVideoDevice,
        deviceLabel,
        audioDeviceId: selectedAudioDevice || null,
        width: preset.width,
        height: preset.height,
        frameRate: preset.fps,
        videoBitsPerSecond: preset.bps,
        mimeType,
        ext,
      })
      const cfg = loadPersistedLiveSession(projectId)!
      const proj: Project = {
        id: projectId,
        name,
        video_path: `${dir}\\seg0000.${ext}`,
        created_at: new Date().toISOString(),
        season: newProjectSeason.trim() || undefined,
        comments: newProjectComments.trim() || undefined,
        ...newProjectExtraFields(),
        source_type: 'live',
      }
      await invoke('create_project', { project: proj })
      await updateStorageInfo()
      if (storageFreeBytes !== null && storageFreeBytes < MIN_FREE_BYTES) {
        const proceed = await confirm(`Quedan ~${(storageFreeBytes / (1024 * 1024 * 1024)).toFixed(1)} GB libres. La grabación podría fallar por falta de espacio.\n\n¿Continuar de todos modos?`, { title: 'Poco espacio en disco', kind: 'warning' })
        if (!proceed) {
          await invoke('discard_live_recording', { projectId })
          clearPersistedLiveSession(projectId)
          return
        }
      }
      liveSession.set(cfg)
      await loadProjects()
      await loadProject(proj)
      showNewProject = false
      resetNewProjectForm()
    } catch (e) {
      liveStartError = `Error al iniciar la grabación en directo: ${e}`
    } finally {
      liveDetecting = false
    }
  }

  async function finishLive(skipConfirm = false) {
    const proj = currentProj
    if (!proj || proj.source_type !== 'live') return
    if (!skipConfirm) {
      const ok = await confirm(`¿Finalizar la grabación del partido "${proj.name}"?\n\nEl vídeo se convertirá en un fichero normal y quedará asociado al proyecto.`)
      if (!ok) return
    }
    finalizingLive = true
    finalizeStatus = 'Deteniendo…'
    try {
      await publish(EVT_LIVE_FINALIZE, {})
      await new Promise(r => setTimeout(r, 600))
      finalizeStatus = 'Convirtiendo…'
      const updated = await invoke<Project>('finalize_live_recording', { projectId: proj.id })
      clearPersistedLiveSession(proj.id)
      isLive.set(false)
      liveRecordingActive.set(false)
      liveSession.set(null)
      currentProj = updated
      currentProject.set(updated)
      videoPath.set(updated.video_path)
      try { sessionStorage.setItem('currentProjId', updated.id); localStorage.setItem('scua:lastProjectId', updated.id) } catch {}
      await loadProjects()
      await publish(EVT_LIVE_FINALIZED, {})
    } catch (e) {
      errorMsg = `Error al finalizar la grabación: ${e}`
    } finally {
      finalizingLive = false
      finalizeStatus = ''
    }
  }

  async function discardLive(skipConfirm = false) {
    const proj = currentProj
    if (!proj || proj.source_type !== 'live') return
    if (!skipConfirm) {
      const ok = await confirm(`¿Descartar "${proj.name}"?\n\nSe eliminará el proyecto Y toda su grabación. Esta acción no se puede deshacer.`, { kind: 'warning' })
      if (!ok) return
    }
    try {
      await publish(EVT_LIVE_DISCARD, {})
      await new Promise(r => setTimeout(r, 400))
      await invoke('discard_live_recording', { projectId: proj.id })
    } catch (e) {
      console.error('Error al descartar la grabación:', e)
    }
    deleteProjectPersist(proj.id)
    clearPersistedLiveSession(proj.id)
    currentProj = null
    currentProject.set(null)
    videoPath.set('')
    events.set([])
    isLive.set(false)
    liveRecordingActive.set(false)
    liveSession.set(null)
    await loadProjects()
  }

  async function resumeLive() {
    const proj = currentProj
    if (!proj || proj.source_type !== 'live') return
    let cfg = get(liveSession)
    if (!cfg || cfg.projectId !== proj.id) {
      cfg = loadPersistedLiveSession(proj.id)
      if (cfg) liveSession.set(cfg)
    }
    await publish(EVT_LIVE_NUDGE, {})
  }

  async function openConfigureLive() {
    const proj = currentProj
    if (!proj || proj.source_type !== 'live') return
    configureLiveError = ''
    showConfigureLive = true
    detectLiveDevices()
    updateStorageInfo()
  }

  async function startLiveForExistingProject() {
    const proj = currentProj
    if (!proj || proj.source_type !== 'live') return
    configureLiveError = ''
    if (!selectedVideoDevice) { configureLiveError = 'Selecciona una cámara o capturadora.'; return }
    liveDetecting = true
    try {
      const { mimeType, ext } = pickMimeType()
      const dir = await invoke<string>('get_live_dir', { projectId: proj.id })
      const preset = LIVE_PRESETS[livePreset]
      const deviceLabel = liveVideoDevices.find(d => d.deviceId === selectedVideoDevice)?.label || 'Cámara'
      persistLiveSession({
        projectId: proj.id,
        projectName: proj.name,
        deviceId: selectedVideoDevice,
        deviceLabel,
        audioDeviceId: selectedAudioDevice || null,
        width: preset.width,
        height: preset.height,
        frameRate: preset.fps,
        videoBitsPerSecond: preset.bps,
        mimeType,
        ext,
      })
      const cfg = loadPersistedLiveSession(proj.id)!
      const updatedProj: Project = { ...proj, video_path: `${dir}\\seg0000.${ext}` }
      await invoke('update_project', { project: updatedProj })
      await updateStorageInfo()
      if (storageFreeBytes !== null && storageFreeBytes < MIN_FREE_BYTES) {
        const proceed = await confirm(`Quedan ~${(storageFreeBytes / (1024 * 1024 * 1024)).toFixed(1)} GB libres. La grabación podría fallar por falta de espacio.\n\n¿Continuar de todos modos?`, { title: 'Poco espacio en disco', kind: 'warning' })
        if (!proceed) {
          clearPersistedLiveSession(proj.id)
          return
        }
      }
      liveSession.set(cfg)
      currentProj = updatedProj
      currentProject.set(updatedProj)
      videoPath.set(updatedProj.video_path)
      showConfigureLive = false
      await loadProjects()
    } catch (e) {
      configureLiveError = `Error al configurar la grabación: ${e}`
    } finally {
      liveDetecting = false
    }
  }

  onMount(async () => {
    restoreRecordingState()
    emitReady()
    setupPanelQuitHandler()
    cleanups.push(setupSyncInitResponder())
    cleanups.push(setupBackgroundFlush())
    cleanups.push(setupAnalysisWindowGroup('panel-control'))
    try {
      const pendingId = localStorage.getItem('scua:open-project')
      if (pendingId) {
        localStorage.removeItem('scua:open-project')
        void handleExternalOpenRequest(pendingId)
      }
    } catch {}
    listen<{ projectId: string }>('projects:open', (ev) => {
      void handleExternalOpenRequest(ev.payload.projectId)
    }).then(u => cleanups.push(u))
    listen('botonera:ready', () => {
      emitBotoneraInit()
    }).then(u => cleanups.push(u))
    listen<{ button: TagButton; detalle_values?: Record<string, string>; time?: number }>('botonera:click', (ev) => {
      handleTag(ev.payload.button, ev.payload.detalle_values, false, undefined, ev.payload.time)
    }).then(u => cleanups.push(u))
    const onKey = (e: KeyboardEvent) => {
      if (e.code !== 'Space') return
      if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement) return
      e.preventDefault()
      isPlaying.update(v => !v)
    }
    window.addEventListener('keydown', onKey)
    cleanups.push(() => window.removeEventListener('keydown', onKey))
    await loadProjects()
  })

  onDestroy(() => {
    for (const fn of cleanups) fn()
  })

  let codeFilters = $derived($currentBotoneraButtons.map(b => ({
    id: b.id,
    code: b.code,
    label: b.label || b.code,
    accion: b.accion ?? '',
    color: b.color,
    mode: b.mode,
    detalles: b.detalles ?? '[]',
  })))

  let codeCounts = $derived.by<Record<string, number>>(() => {
    const counts: Record<string, number> = {}
    for (const ev of $events) {
      counts[ev.code] = (counts[ev.code] ?? 0) + 1
    }
    return counts
  })

  let favoriteCount = $derived($events.filter(e => e.flagged).length)

  let prevCodeKeys = ''
  $effect(() => {
    const keys = codeFilters.map(f => f.code).sort().join(',')
    if (keys !== prevCodeKeys) {
      prevCodeKeys = keys
      clearEventFilters()
    }
  })

  let prevBotId = ''
  $effect(() => {
    const id = $selectedBotoneraId
    if (id && id !== prevBotId) {
      prevBotId = id
      invoke<DetalleDef[]>('get_detalle_defs', { botoneraId: id }).then(defs => { detalleDefs = defs }).catch(() => { detalleDefs = [] })
    }
  })

  async function loadProjects() {
    try {
      const projs = await invoke<Project[]>('get_projects')
      projectList = projs
      projects.set(projs)
    } catch (e) {
      console.error('Failed to load projects:', e)
    }
  }

  async function loadProject(proj: Project) {
    const cur = currentProj
    if (cur && cur.id !== proj.id && cur.source_type === 'live' && get(liveRecordingActive)) {
      await confirm('Hay una grabación en directo activa. Finalízala o descártala antes de abrir otro proyecto.', { title: 'Grabación activa', kind: 'warning' })
      return
    }
    currentProj = proj
    currentProject.set(proj)
    videoPath.set(proj.video_path)
    try {
      if (proj.video_path && !(await invoke<boolean>('path_exists', { path: proj.video_path }))) {
        relinkMissingPath = proj.video_path
      }
    } catch {}

    const liveProj = proj.source_type === 'live'
    isLive.set(liveProj)
    if (liveProj) {
      const savedCfg = loadPersistedLiveSession(proj.id)
      if (savedCfg) liveSession.set(savedCfg)
    } else {
      liveSession.set(null)
    }

    try { sessionStorage.setItem('currentProjId', proj.id) } catch {}
    try { localStorage.setItem('scua:lastProjectId', proj.id) } catch {}

    timelineZoom.set(zoomForProject(proj.id))

    try {
      const evts = await invoke<TagEvent[]>('get_events', { projectId: proj.id })
      events.set(evts)
      selectedEventIds.set(new Set())
    } catch (e) {
      console.error('Failed to load events:', e)
      events.set([])
    }

    try {
      const bList = await invoke<Botonera[]>('get_botoneras')
      botoneras.set(bList)
      let botId = proj.botonera_id ?? $selectedBotoneraId
      if (!botId && bList.length > 0) {
        botId = bList[0].id
      }
      if (botId) {
        await selectBotonera(botId)
      }
    } catch {
      currentBotoneraButtons.set([])
      detalleDefs = []
    }

    clearEventFilters()
    openSubWindows()
    await offerResumePosition(proj)
  }

  async function saveProject() {
    if (!currentProj) return
    saveZoomForProject(currentProj.id, get(timelineZoom))
    persistSaveProject(currentProj)
  }

  async function saveProjectWithFeedback() {
    if (!currentProj) return
    await saveProject()
    savedFeedback = true
    setTimeout(() => savedFeedback = false, 2000)
  }

  // --- Posición de la última sesión ---
  function fmtPos(s: number): string {
    const m = Math.floor(s / 60)
    const sec = Math.floor(s % 60)
    return `${String(m).padStart(2, '0')}:${String(sec).padStart(2, '0')}`
  }

  function saveSessionPosition() {
    try {
      if (!currentProj || currentProj.source_type !== 'file' || get(isLive)) return
      saveZoomForProject(currentProj.id, get(timelineZoom))
      const t = get(currentTime)
      if (!isFinite(t) || t < 1) return
      localStorage.setItem(`scua:lastpos:${currentProj.id}`, String(Math.floor(t)))
    } catch {}
  }

  async function offerResumePosition(proj: Project) {
    try {
      if (proj.source_type !== 'file') return
      const raw = localStorage.getItem(`scua:lastpos:${proj.id}`)
      localStorage.removeItem(`scua:lastpos:${proj.id}`)
      const pos = raw ? parseFloat(raw) : NaN
      if (!isFinite(pos) || pos < 3) return
      const win = getCurrentWebviewWindow()
      try { await win.unminimize() } catch (e) { console.error('unminimize error:', e) }
      try { await win.show() } catch (e) { console.error('show error:', e) }
      try { await win.setFocus() } catch (e) { console.error('focus error:', e) }
      resumePos = pos
    } catch {}
  }

  function resumeContinue() {
    if (resumePos === null) return
    currentTime.set(resumePos)
    resumePos = null
  }

  function resumeRestart() {
    resumePos = null
  }

  async function handleDeleteProject(proj: Project, e: MouseEvent) {
    e.stopPropagation()
    if (!(await confirm(`¿Eliminar proyecto "${proj.name}"?`))) return
    deleteProjectPersist(proj.id)
    if (currentProj?.id === proj.id) {
      currentProj = null
      currentProject.set(null)
      videoPath.set('')
      events.set([])
    }
    await loadProjects()
  }

  async function createNewProject() {
    if (!newProjectName.trim()) return
    errorMsg = ''

    const file = await open({
      multiple: false,
      filters: [{ name: 'Video', extensions: ['mp4', 'avi', 'mov', 'mkv', 'webm', 'm4v'] }],
    })
    if (!file) return

    const proj: Project = {
      id: crypto.randomUUID(),
      name: newProjectName.trim(),
      video_path: file,
      created_at: new Date().toISOString(),
      season: newProjectSeason.trim() || undefined,
      comments: newProjectComments.trim() || undefined,
      ...newProjectExtraFields(),
      source_type: 'file',
    }

    try {
      await invoke('create_project', { project: proj })
      await loadProjects()
      await loadProject(proj)
      showNewProject = false
      resetNewProjectForm()
    } catch (e) {
      errorMsg = `Error: ${e}`
    }
  }

  function openProject(proj: Project) {
    loadProject(proj)
  }

  async function handleExternalOpenRequest(projectId: string) {
    if (!projectId || projectId === currentProj?.id) return
    if (currentProj) {
      const ok = await confirm(`¿Abrir el proyecto solicitado?\n\nSe guardarán los cambios de "${currentProj.name}" antes de cambiar.`, { title: 'Abrir proyecto' })
      if (!ok) return
      saveSessionPosition()
      await saveProject()
    }
    try {
      const projs = await invoke<Project[]>('get_projects')
      const target = projs.find(p => p.id === projectId)
      if (!target) {
        errorMsg = 'No se encontró el proyecto solicitado'
        setTimeout(() => { if (errorMsg.startsWith('No se encontró')) errorMsg = '' }, 4000)
        return
      }
      await loadProject(target)
    } catch (e) {
      errorMsg = `Error al abrir el proyecto: ${e}`
    }
  }

  async function goHome() {
    if (!(await resolveActiveLiveOnExit())) return
    markAllAnalysisClosing()
    await closeSubWindows()
    clearRecordingState()
    try { sessionStorage.removeItem('currentProjId') } catch {}
    const win = getCurrentWebviewWindow()
    await win.destroy()
  }

  async function openExportWindow() {
    const cfg = { label: 'exportar', title: 'SCUA - Exportar', w: 680, h: 860, x: 300, y: 80 }
    try {
      const existing = await WebviewWindow.getByLabel(cfg.label)
      if (existing) { await existing.setFocus(); return }
      new WebviewWindow(cfg.label, {
        url: '/',
        title: cfg.title,
        width: cfg.w,
        height: cfg.h,
        x: cfg.x,
        y: cfg.y,
        decorations: true,
        resizable: true,
      })
    } catch (e) {
      console.error(`Failed to open window ${cfg.label}:`, e)
    }
  }
</script>

<div class="h-screen w-screen bg-surface text-content flex flex-col overflow-hidden">
  <SaveErrorBadge />
  {#if !$hasFullAccess}
    <div class="px-4 py-1.5 bg-yellow-500/15 border-b border-yellow-500/40 text-yellow-600 text-xs flex items-center justify-between flex-shrink-0">
      <span>Modo solo visualización — Las funciones de etiquetado y exportación requieren una licencia válida</span>
      <button type="button" onclick={goHome} class="text-xs font-semibold bg-yellow-500/20 px-2 py-0.5 rounded hover:bg-yellow-500/30 transition-colors cursor-pointer">Ir a Inicio</button>
    </div>
  {/if}
  <header class="bg-surface-alt border-b border-border-light px-4 py-2 flex items-center justify-between flex-shrink-0">
    <div class="flex items-center gap-3">
      <button
        type="button"
        onclick={goHome}
        class="text-content-dim hover:text-content transition-colors mr-1"
        title="Volver al inicio"
      >
        <svg class="w-5 h-5" fill="none" viewBox="0 0 24 24" stroke="currentColor" stroke-width="2">
          <path stroke-linecap="round" stroke-linejoin="round" d="M15 19l-7-7 7-7" />
        </svg>
      </button>
      <span class="text-primary font-bold text-lg">SCUA</span>
      <span class="text-content-dim font-normal text-base ml-2">/ Análisis</span>
      {#if currentProj}
        <span class="text-sm text-content-secondary ml-2">| {currentProj.name}</span>
      {/if}
    </div>

    <div class="flex items-center gap-1.5 flex-shrink-0">
      {#if currentProj}
        <button
          type="button"
          onclick={openExportWindow}
          disabled={$liveRecordingActive || !$hasFullAccess}
          title={!$hasFullAccess ? 'Activa una licencia para exportar' : $liveRecordingActive ? 'Finaliza la grabación antes de exportar' : 'Exportar eventos'}
          class="px-3 py-1.5 bg-green-600 hover:bg-green-500 disabled:bg-surface-raised disabled:text-content-dim text-content-inverse text-sm rounded-lg transition-colors"
        >
          Exportar
        </button>
        <div class="relative">
          <button
            type="button"
            onclick={() => { layoutMenuOpen = !layoutMenuOpen }}
            title="Elegir la disposición de las ventanas de análisis"
            class="px-3 py-1.5 bg-surface-raised hover:bg-surface-hover text-content-secondary text-sm rounded-lg transition-colors"
          >
            Disposición
          </button>
          {#if layoutMenuOpen}
            <div
              bind:this={layoutMenuEl}
              class="absolute right-0 mt-1.5 w-64 bg-surface-alt border border-border rounded-lg shadow-xl z-50 p-2 flex flex-col gap-1 max-h-[70vh]"
            >
              <button
                type="button"
                onclick={() => { showSaveLayout = true; saveLayoutWarning = ''; layoutMenuOpen = false }}
                class="w-full shrink-0 text-left px-2 py-1.5 text-sm text-content hover:bg-surface-hover rounded transition-colors"
              >
                Guardar disposición actual como…
              </button>
              {#if $layoutProfiles.some(p => p.id === selectedLayoutId)}
                {@const ap = $layoutProfiles.find(p => p.id === selectedLayoutId)}
                <button
                  type="button"
                  onclick={() => handleUpdateLayout(ap?.id ?? '')}
                  title="Guardar los cambios actuales en esta disposición"
                  class="w-full shrink-0 text-left px-2 py-1.5 text-sm text-content hover:bg-surface-hover rounded transition-colors"
                >
                  Actualizar «{ap?.name}» con la actual
                </button>
              {/if}
              <div class="border-t border-border my-1 shrink-0"></div>
              <span class="block shrink-0 px-2 pt-1 pb-1 text-[10px] text-content-muted">Disposiciones</span>
              <div class="flex-1 min-h-0 overflow-y-auto flex flex-col gap-1">
              <div class="flex items-center gap-1 group">
                <button
                  type="button"
                  onclick={() => applyDefaultLayout()}
                  title="Volver a la disposición por defecto"
                  class="flex-1 text-left px-2 py-1.5 text-sm rounded transition-colors truncate"
                  class:bg-surface-hover={selectedLayoutId === ''}
                  class:text-content={selectedLayoutId === ''}
                  class:text-content-secondary={selectedLayoutId !== ''}
                  class:hover:bg-surface-hover={selectedLayoutId !== ''}
                >
                  Predeterminada
                </button>
                {#if selectedLayoutId === ''}
                  <span class="text-primary text-xs pr-1" title="Disposición activa">&#10003;</span>
                {/if}
              </div>
              {#each $layoutProfiles as p (p.id)}
                {@const isActive = p.id === selectedLayoutId}
                <div class="flex items-center gap-1 group">
                  <button
                    type="button"
                    onclick={() => { applyLayoutInPlace(p); layoutMenuOpen = false }}
                    title={isActive ? 'Disposición activa' : 'Aplicar esta disposición'}
                    class="flex-1 text-left px-2 py-1.5 text-sm rounded transition-colors truncate"
                    class:bg-surface-hover={isActive}
                    class:text-content={isActive}
                    class:text-content-secondary={!isActive}
                    class:hover:bg-surface-hover={!isActive}
                  >
                    {p.name}
                  </button>
                  {#if isActive}
                    <span class="text-primary text-xs" title="Disposición activa">&#10003;</span>
                  {/if}
                  <button
                    type="button"
                    onclick={() => handleUpdateLayout(p.id)}
                    title="Guardar cambios en esta disposición"
                    class="text-primary hover:text-primary-hover text-xs px-1.5 opacity-0 group-hover:opacity-100 transition-opacity"
                  >&#9998;</button>
                  <button
                    type="button"
                    onclick={() => handleDeleteLayout(p.id)}
                    title="Eliminar disposición"
                    class="text-red-400 hover:text-red-300 text-xs px-1.5 opacity-0 group-hover:opacity-100 transition-opacity"
                  >&#10005;</button>
                </div>
              {/each}
              </div>
            </div>
          {/if}
        </div>
      {/if}
      {#if showSaveLayout}
        <div
          class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-[60]"
          role="presentation"
          onmousedown={(e) => { if (e.target === e.currentTarget) showSaveLayout = false }}
        >
          <div class="bg-surface-alt rounded-xl shadow-2xl w-80 p-4" role="presentation" onmousedown={(e) => e.stopPropagation()}>
            <h3 class="text-sm font-semibold text-content mb-3">Guardar disposición</h3>
            <input
              type="text"
              bind:value={newLayoutName}
              placeholder="Nombre (ej: Trabajo, Presentación)"
              class="w-full bg-surface-raised text-content rounded px-2 py-1.5 text-sm border border-border mb-3"
              onkeydown={(e) => { if (e.key === 'Enter') handleSaveLayout() }}
            />
            {#if saveLayoutWarning}
              <p class="text-amber-400 text-xs mb-3">{saveLayoutWarning}</p>
            {/if}
            <div class="flex gap-2 justify-end">
              <button type="button" onclick={() => { showSaveLayout = false; newLayoutName = '' }} class="px-3 py-1.5 text-sm bg-surface-raised hover:bg-surface-hover rounded transition-colors">Cancelar</button>
              <button type="button" onclick={handleSaveLayout} disabled={!newLayoutName.trim()} class="px-3 py-1.5 text-sm bg-primary hover:bg-primary-hover text-content-inverse rounded transition-colors disabled:opacity-40">Guardar</button>
            </div>
          </div>
        </div>
      {/if}
      {#if resumePos !== null}
        <div
          class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-[70]"
          role="presentation"
          onmousedown={(e) => { if (e.target === e.currentTarget) resumeRestart() }}
        >
          <div class="bg-surface-alt rounded-xl shadow-2xl w-96 p-5 space-y-4" role="presentation" onmousedown={(e) => e.stopPropagation()}>
            <h3 class="text-sm font-semibold text-content">Reanudar análisis</h3>
            <p class="text-sm text-content-secondary leading-relaxed">
              La sesión anterior terminó en <span class="text-content font-semibold">{fmtPos(resumePos)}</span>.
              <br />
              ¿Posicionar el vídeo en ese punto?
            </p>
            <div class="flex gap-2">
              <button type="button" onclick={resumeContinue} class="flex-1 py-2 px-3 text-sm bg-primary hover:bg-primary-hover text-content-inverse rounded-lg transition-colors">
                Continuar ahí
              </button>
              <button type="button" onclick={resumeRestart} class="flex-1 py-2 px-3 text-sm bg-surface-raised hover:bg-surface-hover text-content rounded-lg transition-colors">
                Desde el principio
              </button>
            </div>
          </div>
        </div>
      {/if}
      {#if currentProj?.source_type === 'live'}
        {#if hasPersistedLiveSession}
          {#if !$liveRecordingActive && !finalizingLive}
            <button
              type="button"
              onclick={resumeLive}
              class="px-3 py-1.5 bg-yellow-500 hover:bg-yellow-400 text-black text-sm rounded-lg transition-colors"
              title="Volver a conectar y continuar grabando"
            >
              Reanudar
            </button>
          {/if}
          <button
            type="button"
            onclick={() => finishLive()}
            disabled={finalizingLive}
            class="px-3 py-1.5 bg-red-600 hover:bg-red-500 disabled:bg-surface-raised disabled:text-content-dim text-content-inverse text-sm rounded-lg transition-colors"
          >
            {finalizingLive ? (finalizeStatus || 'Finalizando…') : 'Finalizar partido'}
          </button>
          <button
            type="button"
            onclick={() => discardLive()}
            disabled={finalizingLive}
            class="px-3 py-1.5 border border-red-600 text-red-500 hover:bg-red-600/10 disabled:opacity-50 text-sm rounded-lg transition-colors"
          >
            Descartar
          </button>
        {:else}
          <button
            type="button"
            onclick={openConfigureLive}
            class="px-3 py-1.5 bg-red-600 hover:bg-red-500 text-content-inverse text-sm rounded-lg transition-colors"
            title="Configurar cámara y comenzar grabación"
          >
            Configurar grabación
          </button>
          <button
            type="button"
            onclick={() => discardLive()}
            disabled={finalizingLive}
            class="px-3 py-1.5 border border-red-600 text-red-500 hover:bg-red-600/10 disabled:opacity-50 text-sm rounded-lg transition-colors"
          >
            Descartar
          </button>
        {/if}
      {/if}
      <button
        type="button"
        onclick={() => showFilters = !showFilters}
        class="text-xs px-2 py-1 rounded border border-border bg-surface-raised hover:bg-surface-hover text-content-secondary transition-colors whitespace-nowrap"
        class:text-primary={showFilters}
        class:border-primary={showFilters}
      >▾ Filtros</button>
    </div>

    <div class="flex items-center gap-2">
      <select
        class="bg-surface-raised text-content text-sm rounded-lg px-3 py-1.5 border border-border max-w-48"
        onchange={(e) => {
          const id = (e.target as HTMLSelectElement).value
          if (!id) { closeSubWindows(); return }
          const proj = projectList.find(p => p.id === id)
          if (proj) loadProject(proj)
        }}
      >
        <option value="">-- Seleccionar proyecto --</option>
        {#each projectList as proj (proj.id)}
          <option value={proj.id} selected={currentProj?.id === proj.id}>
            {proj.name}
          </option>
        {/each}
      </select>

      {#if currentProj}
        <select
          class="bg-surface-raised text-content text-sm rounded-lg px-3 py-1.5 border border-border max-w-40"
          onchange={(e) => {
            const id = (e.target as HTMLSelectElement).value
            if (id) selectBotonera(id)
          }}
        >
          {#each $botoneras as bot (bot.id)}
            <option value={bot.id} selected={$selectedBotoneraId === bot.id}>
              {bot.name}
            </option>
          {/each}
        </select>
      {/if}

      <button
        type="button"
        onclick={() => showNewProject = true}
        class="px-3 py-1.5 bg-primary hover:bg-primary-hover text-content-inverse text-sm rounded-lg transition-colors"
      >
        + Nuevo
      </button>

      {#if currentProj}
        <button
          type="button"
          onclick={saveProject}
          class="px-3 py-1.5 bg-accent hover:bg-accent-hover text-content-inverse text-sm rounded-lg transition-colors"
          title="Guardar proyecto"
        >
          Guardar
        </button>
        <button
          type="button"
          onclick={() => { if (currentProj) handleDeleteProject(currentProj, new MouseEvent('click')) }}
          class="px-3 py-1.5 bg-red-700 hover:bg-red-600 text-content-inverse text-sm rounded-lg transition-colors"
        >
          Eliminar
        </button>
      {/if}

      <div class="ml-2">
        {#if savedFeedback}
          <span class="text-green-400 text-xs animate-pulse">✓ Guardado</span>
        {/if}
      </div>

      <button
        type="button"
        onclick={() => showHelp = true}
        class="w-7 h-7 flex items-center justify-center rounded-full text-content-dim hover:text-content hover:bg-surface-raised transition-colors text-sm font-bold"
        title="Ayuda — Análisis"
      >?</button>
    </div>
  </header>

  {#if showFilters}
    <div class="flex flex-wrap gap-1 items-center px-3 py-1 border-b border-border-light flex-shrink-0 bg-surface-alt">
      {#each codeFilters as filter}
        <button
          type="button"
          onclick={() => toggleFilter(filter.code)}
          class="text-xs px-2 py-0.5 rounded-full border-2 font-medium transition-all"
          style="border-color: {filter.color}; color: {$selectedFilters.has(filter.code) ? 'white' : filter.color}; background: {$selectedFilters.has(filter.code) ? filter.color : 'transparent'}; box-shadow: {$selectedFilters.has(filter.code) ? '0 0 8px ' + filter.color + '88' : 'none'};"
        ><span class="mr-1.5 text-[10px] opacity-80">{codeCounts[filter.code] ?? 0}</span>{filter.code}</button>
      {/each}
      <button
        type="button"
        onclick={() => showFavoritesOnly.update(v => !v)}
        class="text-xs px-2 py-0.5 rounded-full border-2 font-medium transition-all"
        class:bg-yellow-500={$showFavoritesOnly}
        class:text-content-inverse={$showFavoritesOnly}
        class:border-yellow-500={$showFavoritesOnly}
        class:text-yellow-500={!$showFavoritesOnly}
        class:border-yellow-600={!$showFavoritesOnly}
      ><span class="mr-1 text-[10px] opacity-80">{favoriteCount}</span>★ Favoritos</button>
    </div>
  {/if}

  <div class="flex-1 min-h-0">
    <Timeline {codeFilters} />
  </div>
</div>

{#if showNewProject}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) showNewProject = false }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[420px] max-h-[85vh] flex flex-col" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="flex-shrink-0 px-6 pt-5 pb-3 text-lg font-semibold text-content">Nuevo Proyecto</h2>

      <div class="mx-6 flex-shrink-0 flex gap-1 p-1 bg-surface-raised rounded-lg mb-3">
        <button
          type="button"
          onclick={() => { newProjectSource = 'file' }}
          class="flex-1 px-3 py-1.5 rounded-md text-sm font-medium transition-colors"
          class:bg-primary={newProjectSource === 'file'}
          class:text-content-inverse={newProjectSource === 'file'}
          class:text-content-secondary={newProjectSource !== 'file'}
          class:hover:bg-surface-hover={newProjectSource !== 'file'}
        >Desde fichero</button>
        <button
          type="button"
          onclick={() => { newProjectSource = 'live'; liveStartError = ''; if (liveVideoDevices.length === 0) detectLiveDevices(); updateStorageInfo() }}
          class="flex-1 px-3 py-1.5 rounded-md text-sm font-medium transition-colors"
          class:bg-primary={newProjectSource === 'live'}
          class:text-content-inverse={newProjectSource === 'live'}
          class:text-content-secondary={newProjectSource !== 'live'}
          class:hover:bg-surface-hover={newProjectSource !== 'live'}
        >En directo</button>
      </div>

      <div class="overflow-y-auto px-6 pb-6 min-h-0">
        <div class="space-y-4">
          <div>
            <label for="projectName" class="block text-sm text-content-secondary mb-1">Nombre del proyecto</label>
          <input
            id="projectName"
            type="text"
            bind:value={newProjectName}
            placeholder="Ej: Partido vs Rival FC"
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            onkeydown={(e) => e.key === 'Enter' && newProjectSource === 'file' && createNewProject()}
          />
        </div>

        <div>
          <label for="projectSeason" class="block text-sm text-content-secondary mb-1">Temporada <span class="text-content-muted">(opcional)</span></label>
          <input
            id="projectSeason"
            type="text"
            bind:value={newProjectSeason}
            placeholder="Ej: 2025-2026"
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
          />
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label for="projectHomeTeam" class="block text-sm text-content-secondary mb-1">Equipo local <span class="text-content-muted">(opcional)</span></label>
            <input
              id="projectHomeTeam"
              type="text"
              bind:value={newProjectHomeTeam}
              placeholder="Ej: Rival FC"
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            />
          </div>
          <div>
            <label for="projectAwayTeam" class="block text-sm text-content-secondary mb-1">Equipo visitante <span class="text-content-muted">(opcional)</span></label>
            <input
              id="projectAwayTeam"
              type="text"
              bind:value={newProjectAwayTeam}
              placeholder="Opcional"
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            />
          </div>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label for="projectMatchDate" class="block text-sm text-content-secondary mb-1">Fecha del partido <span class="text-content-muted">(opcional)</span></label>
            <input
              id="projectMatchDate"
              type="date"
              bind:value={newProjectMatchDate}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm [color-scheme:dark]"
            />
          </div>
          <div>
            <label for="projectResult" class="block text-sm text-content-secondary mb-1">Resultado <span class="text-content-muted">(opcional)</span></label>
            <input
              id="projectResult"
              type="text"
              bind:value={newProjectResult}
              placeholder="Ej: 2-1"
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            />
          </div>
        </div>

        <div class="grid grid-cols-2 gap-3">
          <div>
            <label for="projectCompetition" class="block text-sm text-content-secondary mb-1">Competición <span class="text-content-muted">(opcional)</span></label>
            <input
              id="projectCompetition"
              type="text"
              bind:value={newProjectCompetition}
              placeholder="Ej: Liga"
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            />
          </div>
          <div>
            <label for="projectMatchday" class="block text-sm text-content-secondary mb-1">Jornada <span class="text-content-muted">(opcional)</span></label>
            <input
              id="projectMatchday"
              type="text"
              bind:value={newProjectMatchday}
              placeholder="Ej: J12"
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            />
          </div>
        </div>

        <div>
          <label for="projectComments" class="block text-sm text-content-secondary mb-1">Comentarios <span class="text-content-muted">(opcional)</span></label>
          <textarea
            id="projectComments"
            bind:value={newProjectComments}
            placeholder="Notas adicionales..."
            rows="2"
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm resize-none"
          ></textarea>
        </div>

        {#if errorMsg}
          <p class="text-red-400 text-xs">{errorMsg}</p>
        {/if}

        {#if newProjectSource === 'file'}
          <p class="text-xs text-content-dim">Se abrirá el selector de archivos para elegir el video.</p>
        {:else}
          <div>
            <label for="liveCamera" class="block text-sm text-content-secondary mb-1">Cámara / capturadora</label>
            <select
              id="liveCamera"
              bind:value={selectedVideoDevice}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            >
              {#if liveVideoDevices.length === 0}
                <option value="">— Sin dispositivos detectados —</option>
              {:else}
                {#each liveVideoDevices as dev, i (dev.deviceId)}
                  <option value={dev.deviceId}>{dev.label || `Cámara ${i + 1}`}</option>
                {/each}
              {/if}
            </select>
            <button
              type="button"
              onclick={detectLiveDevices}
              disabled={liveDetecting}
              class="mt-1 text-xs text-primary hover:underline disabled:opacity-50"
            >
              {liveDetecting ? 'Detectando…' : '↻ Volver a detectar cámaras'}
            </button>
          </div>

          <div>
            <label for="liveAudio" class="block text-sm text-content-secondary mb-1">Audio <span class="text-content-muted">(micrófono o audio de la capturadora)</span></label>
            <select
              id="liveAudio"
              bind:value={selectedAudioDevice}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            >
              <option value="">Sin audio</option>
              {#each liveAudioDevices as dev (dev.deviceId)}
                <option value={dev.deviceId}>{dev.label || 'Micrófono'}</option>
              {/each}
            </select>
          </div>

          <div>
            <label for="livePreset" class="block text-sm text-content-secondary mb-1">Calidad de grabación</label>
            <select
              id="livePreset"
              bind:value={livePreset}
              class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
            >
              {#each Object.entries(LIVE_PRESETS) as [key, preset] (key)}
                <option value={key}>{preset.label}</option>
              {/each}
            </select>
          </div>

          {#if storageFreeBytes !== null}
            <p class="text-xs" class:text-red-400={storageFreeBytes < MIN_FREE_BYTES} class:text-content-dim={storageFreeBytes >= MIN_FREE_BYTES}>
              Espacio libre: ~{(storageFreeBytes / (1024 * 1024 * 1024)).toFixed(1)} GB{storageFreeBytes < MIN_FREE_BYTES ? ' — ¡espacio insuficiente!' : ''}
            </p>
          {/if}

          <p class="text-xs text-content-dim">El partido se verá en el visor y se grabará automáticamente a disco. Al terminar, pulsa «Finalizar partido».</p>

          {#if liveStartError}
            <p class="text-red-400 text-xs">{liveStartError}</p>
          {/if}
        {/if}

        <div class="flex gap-2">
          {#if newProjectSource === 'file'}
            <button
              type="button"
              onclick={createNewProject}
              disabled={!newProjectName.trim()}
              class="flex-1 py-2 bg-primary hover:bg-primary-hover disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm font-medium transition-colors"
            >
              Crear y seleccionar video
            </button>
          {:else}
            <button
              type="button"
              onclick={startLiveProject}
              disabled={!newProjectName.trim() || !selectedVideoDevice || liveDetecting}
              class="flex-1 py-2 bg-red-600 hover:bg-red-500 disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm font-medium transition-colors"
            >
              Iniciar directo
            </button>
          {/if}
          <button type="button" onclick={() => showNewProject = false} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">
            Cancelar
          </button>
        </div>
        </div>
      </div>
    </div>
  </div>
{/if}

{#if showOpenProjectDialog}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) showOpenProjectDialog = false }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[420px] p-6" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="text-lg font-semibold text-content mb-4">Abrir Proyecto</h2>
      {#if projectList.length === 0}
        <p class="text-sm text-content-dim">No hay proyectos disponibles.</p>
      {:else}
        <div class="space-y-1 max-h-60 overflow-auto">
          {#each projectList as proj (proj.id)}
            <button
              type="button"
              onclick={() => { showOpenProjectDialog = false; openProject(proj) }}
              class="block w-full text-left px-3 py-2 hover:bg-surface-raised rounded-lg transition-colors text-sm text-content"
            >{proj.name}</button>
          {/each}
        </div>
      {/if}
      <button onclick={() => showOpenProjectDialog = false} class="w-full mt-4 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">Cancelar</button>
    </div>
  </div>
{/if}

{#if showConfigureLive}
  <div class="fixed inset-0 bg-surface-video/60 flex items-center justify-center z-50" role="presentation" onmousedown={(e) => { if (e.target === e.currentTarget) showConfigureLive = false }}>
    <div class="bg-surface-alt rounded-xl shadow-2xl w-[420px] max-h-[85vh] flex flex-col" role="presentation" onmousedown={(e) => e.stopPropagation()}>
      <h2 class="flex-shrink-0 px-6 pt-5 pb-1 text-lg font-semibold text-content">Configurar grabación</h2>
      <p class="flex-shrink-0 px-6 pb-3 text-sm text-content-dim">{currentProj?.name}</p>

      <div class="overflow-y-auto px-6 min-h-0">
        <div class="space-y-4">
          <div>
            <label for="cfgLiveCamera" class="block text-sm text-content-secondary mb-1">Cámara / capturadora</label>
          <select
            id="cfgLiveCamera"
            bind:value={selectedVideoDevice}
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
          >
            {#if liveVideoDevices.length === 0}
              <option value="">— Sin dispositivos detectados —</option>
            {:else}
              {#each liveVideoDevices as dev, i (dev.deviceId)}
                <option value={dev.deviceId}>{dev.label || `Cámara ${i + 1}`}</option>
              {/each}
            {/if}
          </select>
          <button
            type="button"
            onclick={detectLiveDevices}
            disabled={liveDetecting}
            class="mt-1 text-xs text-primary hover:underline disabled:opacity-50"
          >
            {liveDetecting ? 'Detectando…' : '↻ Volver a detectar cámaras'}
          </button>
        </div>

        <div>
          <label for="cfgLiveAudio" class="block text-sm text-content-secondary mb-1">Audio <span class="text-content-muted">(micrófono o audio de la capturadora)</span></label>
          <select
            id="cfgLiveAudio"
            bind:value={selectedAudioDevice}
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
          >
            <option value="">Sin audio</option>
            {#each liveAudioDevices as dev (dev.deviceId)}
              <option value={dev.deviceId}>{dev.label || 'Micrófono'}</option>
            {/each}
          </select>
        </div>

        <div>
          <label for="cfgLivePreset" class="block text-sm text-content-secondary mb-1">Calidad de grabación</label>
          <select
            id="cfgLivePreset"
            bind:value={livePreset}
            class="w-full bg-surface-raised text-content rounded-lg px-3 py-2 border border-border text-sm"
          >
            {#each Object.entries(LIVE_PRESETS) as [key, preset] (key)}
              <option value={key}>{preset.label}</option>
            {/each}
          </select>
        </div>

        {#if storageFreeBytes !== null}
          <p class="text-xs" class:text-red-400={storageFreeBytes < MIN_FREE_BYTES} class:text-content-dim={storageFreeBytes >= MIN_FREE_BYTES}>
            Espacio libre: ~{(storageFreeBytes / (1024 * 1024 * 1024)).toFixed(1)} GB{storageFreeBytes < MIN_FREE_BYTES ? ' — ¡espacio insuficiente!' : ''}
          </p>
        {/if}

        <p class="text-xs text-content-dim">Al iniciar, el partido se verá en el visor y se grabará automáticamente a disco. Al terminar, pulsa «Finalizar partido».</p>

        {#if configureLiveError}
          <p class="text-red-400 text-xs">{configureLiveError}</p>
        {/if}
        </div>
      </div>

      <div class="flex-shrink-0 flex gap-2 mt-5 px-6 pb-5">
        <button
          type="button"
          onclick={startLiveForExistingProject}
          disabled={!selectedVideoDevice || liveDetecting}
          class="flex-1 py-2 bg-red-600 hover:bg-red-500 disabled:bg-surface-raised disabled:text-content-dim text-content-inverse rounded-lg text-sm font-medium transition-colors"
        >
          {liveDetecting ? 'Detectando…' : 'Iniciar directo'}
        </button>
        <button type="button" onclick={() => showConfigureLive = false} class="flex-1 py-2 bg-surface-raised hover:bg-surface-hover text-content rounded-lg text-sm transition-colors">
          Cancelar
        </button>
      </div>
    </div>
  </div>
{/if}

<HelpModal show={showHelp} section="analysis" onclose={() => showHelp = false} />

<VideoRelinkModal open={relinkMissingPath !== ''} missingPath={relinkMissingPath} onclose={() => relinkMissingPath = ''} />

<style>
  :global(body) {
    margin: 0;
    overflow: hidden;
  }
</style>
