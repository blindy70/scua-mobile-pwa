<script lang="ts">
  import { untrack } from 'svelte'
  import { invoke } from '@tauri-apps/api/core'
  import { join } from '@tauri-apps/api/path'
  import { save, confirm as dialogConfirm } from '@tauri-apps/plugin-dialog'
  import type { DrawingStroke, DrawingPoint } from '../types'
  import { currentTime, videoDuration, videoPath } from '../stores/videoStore'
  import { videoElement } from '../stores/videoRefStore'
  import { activeEventId } from '../stores/uiStore'
  import { filteredEvents } from '../stores/eventStore'
  import { hasFullAccess } from '../stores/licenseStore'
  import { get } from 'svelte/store'

  let {
    projectId,
    initialStrokes = [] as DrawingStroke[],
    enabled = false,
    onSave,
    onClose,
  }: {
    projectId: string
    initialStrokes?: DrawingStroke[]
    enabled: boolean
    onSave: (strokes: DrawingStroke[]) => void
    onClose: () => void
  } = $props()

  let videoEl = $derived($videoElement)

  let canvasEl = $state<HTMLCanvasElement | null>(null)
  let ctx: CanvasRenderingContext2D | null = null
  // svelte-ignore state_referenced_locally
  let strokes = $state<DrawingStroke[]>(initialStrokes)
  let wasEnabled = $state(false)
  $effect(() => {
    if (enabled && !wasEnabled) {
      strokes = initialStrokes
      redoStack = []
      drawVersion++
    }
    wasEnabled = enabled
  })
  let redoStack = $state<DrawingStroke[][]>([])
  let currentStroke: DrawingPoint[] = $state([])
  let currentTool = $state<DrawingStroke['tool'] | 'eraser' | 'select'>('pen')
  let currentColor = $state('#ff0000')
  let currentWidth = $state(3)
  let currentOpacity = $state(1)
  let globalLayerOpacity = $state(1)
  let isDrawing = $state(false)
  let startPoint: DrawingPoint | null = $state(null)
  let previewStroke: DrawingPoint[] = $state([])
  let drawVersion = $state(0)

  let ro: ResizeObserver | null = null

  // text tool
  let textInputPos = $state<DrawingPoint | null>(null)
  let textInputValue = $state('')

  // polygon tool
  let polygonPoints = $state<DrawingPoint[]>([])

  // angle tool
  let anglePoints = $state<DrawingPoint[]>([])

  // select tool
  let selectedStrokeIdx = $state<number | null>(null)
  let isDraggingSelected = $state(false)
  let dragOffset: DrawingPoint = { x: 0, y: 0 }
  let resizeHandle = $state<string | null>(null)
  let resizeOrigBounds = $state<{ minX: number; minY: number; maxX: number; maxY: number } | null>(null)
  let resizeOrigPoints = $state<DrawingPoint[] | null>(null)

  // curved-arrow
  let arrowPts = $state<DrawingPoint[]>([])

  // timeline state
  let timelineDragType = $state<'start' | 'end' | 'move' | null>(null)
  let timelineDragIdx = $state<number | null>(null)
  let timelineSeeking = $state(false)
  let timelineMarkers = $state<{ time: number; label: string }[]>([])
  let zoomStart = $state(0)
  let zoomEnd = $state(0)

  const ERASER_THRESHOLD = 0.025
  const HIT_THRESHOLD = 0.025

  function normalizePt(e: PointerEvent): DrawingPoint {
    if (!canvasEl || !videoEl) return { x: 0, y: 0 }
    const rect = videoEl.getBoundingClientRect()
    return {
      x: (e.clientX - rect.left) / rect.width,
      y: (e.clientY - rect.top) / rect.height,
    }
  }

  function resize() {
    if (!canvasEl || !videoEl) return
    const rect = videoEl.getBoundingClientRect()
    const dpr = window.devicePixelRatio || 1
    canvasEl.width = rect.width * dpr
    canvasEl.height = rect.height * dpr
    canvasEl.style.width = `${rect.width}px`
    canvasEl.style.height = `${rect.height}px`
    ctx = canvasEl.getContext('2d')
    if (ctx) ctx.setTransform(dpr, 0, 0, dpr, 0, 0)
    untrack(() => drawVersion++)
  }

  function getStrokeTimes(): { startTime: number; endTime: number; eventId?: string } {
    const now = $currentTime
    const aeId = $activeEventId
    if (aeId) {
      const ev = $filteredEvents.find(e => e.id === aeId)
      if (ev) {
        const startTime = Math.max(ev.start_time, Math.min(now, ev.end_time - 0.1))
        return { startTime, endTime: ev.end_time, eventId: aeId }
      }
    }
    const defaultEnd = Math.max(now + 3, $videoDuration > 0 ? Math.min(now + 3, $videoDuration) : now + 3)
    return { startTime: now, endTime: Math.max(now + 0.1, defaultEnd) }
  }

  function dist(a: DrawingPoint, b: DrawingPoint) {
    return Math.sqrt((a.x - b.x) ** 2 + (a.y - b.y) ** 2)
  }

  function pointToSegmentDist(p: DrawingPoint, a: DrawingPoint, b: DrawingPoint) {
    const dx = b.x - a.x, dy = b.y - a.y
    const lenSq = dx * dx + dy * dy
    if (lenSq === 0) return dist(p, a)
    let t = ((p.x - a.x) * dx + (p.y - a.y) * dy) / lenSq
    t = Math.max(0, Math.min(1, t))
    return dist(p, { x: a.x + t * dx, y: a.y + t * dy })
  }

  function hitTestStroke(pt: DrawingPoint, stroke: DrawingStroke): boolean {
    if (stroke.tool === 'text' && stroke.points.length > 0) {
      return dist(pt, stroke.points[0]) < HIT_THRESHOLD * 3
    }
    for (let i = 0; i < stroke.points.length - 1; i++) {
      if (pointToSegmentDist(pt, stroke.points[i], stroke.points[i + 1]) < HIT_THRESHOLD) return true
    }
    if (stroke.points.length > 0 && dist(pt, stroke.points[stroke.points.length - 1]) < HIT_THRESHOLD) return true
    return false
  }

  function hitTestAll(pt: DrawingPoint): number {
    for (let i = strokes.length - 1; i >= 0; i--) {
      if (hitTestStroke(pt, strokes[i])) return i
    }
    return -1
  }

  function getStrokeBounds(stroke: DrawingStroke): { minX: number; minY: number; maxX: number; maxY: number } | null {
    if (stroke.points.length === 0) return null
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity
    for (const p of stroke.points) {
      if (p.x < minX) minX = p.x
      if (p.y < minY) minY = p.y
      if (p.x > maxX) maxX = p.x
      if (p.y > maxY) maxY = p.y
    }
    return { minX, minY, maxX, maxY }
  }

  function hitTestHandle(pt: DrawingPoint, bounds: { minX: number; minY: number; maxX: number; maxY: number }): string | null {
    const r = 0.025
    const corners: [string, number, number][] = [
      ['tl', bounds.minX, bounds.minY],
      ['tr', bounds.maxX, bounds.minY],
      ['bl', bounds.minX, bounds.maxY],
      ['br', bounds.maxX, bounds.maxY],
    ]
    for (const [id, hx, hy] of corners) {
      if (Math.abs(pt.x - hx) < r && Math.abs(pt.y - hy) < r) return id
    }
    return null
  }

  function handlePointerDown(e: PointerEvent) {
    if (!enabled || !videoEl) return
    const pt = normalizePt(e)

    if (currentTool === 'eraser') {
      const idx = hitTestAll(pt)
      if (idx >= 0) {
        redoStack = []
        strokes = strokes.filter((_, i) => i !== idx)
        if (selectedStrokeIdx === idx) selectedStrokeIdx = null
        else if (selectedStrokeIdx !== null && selectedStrokeIdx > idx) selectedStrokeIdx--
        drawVersion++
      }
      return
    }

    if (currentTool === 'select') {
      const idx = hitTestAll(pt)
      if (idx >= 0) {
        selectedStrokeIdx = idx
        const s = strokes[idx]
        const bounds = getStrokeBounds(s)
        if (bounds) {
          const handle = hitTestHandle(pt, bounds)
          if (handle) {
            resizeHandle = handle
            resizeOrigBounds = bounds
            resizeOrigPoints = strokes[idx].points
            return
          }
        }
        dragOffset = { x: pt.x - s.points[0].x, y: pt.y - s.points[0].y }
        isDraggingSelected = true
        return
      }
      selectedStrokeIdx = null
      drawVersion++
      return
    }

    if (currentTool === 'text') {
      textInputPos = pt
      textInputValue = ''
      return
    }

    if (currentTool === 'polygon') {
      polygonPoints = [...polygonPoints, pt]
      draw()
      return
    }

    if (currentTool === 'angle') {
      if (anglePoints.length < 3) {
        anglePoints = [...anglePoints, pt]
        draw()
        if (anglePoints.length === 3) finishAngle()
      }
      return
    }

    if (currentTool === 'curved-arrow') {
      if (arrowPts.length === 0) {
        arrowPts = [pt]
        draw()
      } else {
        finishCurvedArrow(pt)
      }
      return
    }

    if (currentTool === 'highlighter') {
      startPoint = pt
      currentStroke = [pt]
      isDrawing = true
      if (canvasEl) canvasEl.setPointerCapture(e.pointerId)
      return
    }

    startPoint = pt
    currentStroke = [pt]
    isDrawing = true
    if (canvasEl) canvasEl.setPointerCapture(e.pointerId)
  }

  function finishAngle() {
    if (anglePoints.length < 3) return
    const { startTime, endTime, eventId } = getStrokeTimes()
    const stroke: DrawingStroke = {
      tool: 'angle',
      points: [...anglePoints],
      color: currentColor,
      width: currentWidth,
      opacity: currentOpacity < 1 ? currentOpacity : undefined,
      startTime, endTime, eventId,
    }
    redoStack = []
    strokes = [...strokes, stroke]
    anglePoints = []
    drawVersion++
  }

  function finishCurvedArrow(endPt: DrawingPoint) {
    if (arrowPts.length < 1) return
    const { startTime, endTime, eventId } = getStrokeTimes()
    const start = arrowPts[0]
    const mid = { x: (start.x + endPt.x) / 2, y: (start.y + endPt.y) / 2 }
    const dx = endPt.x - start.x, dy = endPt.y - start.y
    const perpX = -dy * 0.3, perpY = dx * 0.3
    const cp = { x: mid.x + perpX, y: mid.y + perpY }
    const stroke: DrawingStroke = {
      tool: 'curved-arrow',
      points: [start, cp, endPt],
      color: currentColor,
      width: currentWidth,
      opacity: currentOpacity < 1 ? currentOpacity : undefined,
      startTime, endTime, eventId,
    }
    redoStack = []
    strokes = [...strokes, stroke]
    arrowPts = []
    drawVersion++
  }

  function handlePointerMove(e: PointerEvent) {
    if (!videoEl) return
    const pt = normalizePt(e)

    if (resizeHandle && selectedStrokeIdx !== null && resizeOrigBounds) {
      const { minX, minY, maxX, maxY } = resizeOrigBounds
      let anchorX: number, anchorY: number, origCornerX: number, origCornerY: number
      if (resizeHandle === 'tl') { anchorX = maxX; anchorY = maxY; origCornerX = minX; origCornerY = minY }
      else if (resizeHandle === 'tr') { anchorX = minX; anchorY = maxY; origCornerX = maxX; origCornerY = minY }
      else if (resizeHandle === 'bl') { anchorX = maxX; anchorY = minY; origCornerX = minX; origCornerY = maxY }
      else if (resizeHandle === 'br') { anchorX = minX; anchorY = minY; origCornerX = maxX; origCornerY = maxY }
      else return
      let scaleX = (pt.x - anchorX) / (origCornerX - anchorX)
      let scaleY = (pt.y - anchorY) / (origCornerY - anchorY)
      if (scaleX <= 0 || scaleY <= 0) return
      if (scaleX > 20) scaleX = 20
      if (scaleY > 20) scaleY = 20
      if (scaleX < 0.05) scaleX = 0.05
      if (scaleY < 0.05) scaleY = 0.05
      strokes = strokes.map((st, i) =>
        i === selectedStrokeIdx && resizeOrigPoints
          ? { ...st, points: resizeOrigPoints.map(p => ({ x: anchorX + (p.x - anchorX) * scaleX, y: anchorY + (p.y - anchorY) * scaleY })) }
          : st
      )
      drawVersion++
      return
    }

    if (isDraggingSelected && selectedStrokeIdx !== null) {
      const s = strokes[selectedStrokeIdx]
      const dx = pt.x - s.points[0].x - dragOffset.x
      const dy = pt.y - s.points[0].y - dragOffset.y
      if (Math.abs(dx) > 0.001 || Math.abs(dy) > 0.001) {
        strokes = strokes.map((st, i) =>
          i === selectedStrokeIdx
            ? { ...st, points: st.points.map(p => ({ x: p.x + dx, y: p.y + dy })) }
            : st
        )
        dragOffset = { x: pt.x - strokes[selectedStrokeIdx].points[0].x, y: pt.y - strokes[selectedStrokeIdx].points[0].y }
        drawVersion++
      }
      return
    }

    if (currentTool === 'curved-arrow' && arrowPts.length === 1) {
      previewStroke = [arrowPts[0], pt]
      draw()
      return
    }

    if (currentTool === 'polygon' && polygonPoints.length > 0) {
      previewStroke = [polygonPoints[polygonPoints.length - 1], pt]
      draw()
      return
    }

    if (currentTool === 'angle' && anglePoints.length > 0 && anglePoints.length < 3) {
      previewStroke = [anglePoints[anglePoints.length - 1], pt]
      draw()
      return
    }

    if (!isDrawing || !startPoint) return
    const pt2 = normalizePt(e)

    if (currentTool === 'pen' || currentTool === 'highlighter') {
      currentStroke = [...currentStroke, pt2]
    } else {
      previewStroke = [startPoint, pt2]
    }
    draw()
  }

  function handlePointerUp(e: PointerEvent) {
    if (resizeHandle) {
      resizeHandle = null
      resizeOrigBounds = null
      resizeOrigPoints = null
      return
    }
    if (isDraggingSelected) {
      isDraggingSelected = false
      return
    }

    if (!isDrawing || currentTool === 'eraser' || currentTool === 'select') return
    isDrawing = false

    const { startTime, endTime, eventId } = getStrokeTimes()
    let finalStroke: DrawingStroke | null = null

    if (currentTool === 'pen') {
      if (currentStroke.length < 2) return
      finalStroke = { tool: 'pen', points: currentStroke, color: currentColor, width: currentWidth, opacity: currentOpacity < 1 ? currentOpacity : undefined, startTime, endTime, eventId }
    } else if (currentTool === 'highlighter') {
      if (currentStroke.length < 2) return
      finalStroke = { tool: 'highlighter', points: currentStroke, color: '#ffff00', width: Math.max(currentWidth, 6), opacity: 0.3, startTime, endTime, eventId }
    } else if (currentTool === 'line') {
      if (previewStroke.length < 2) return
      finalStroke = { tool: 'line', points: previewStroke, color: currentColor, width: currentWidth, opacity: currentOpacity < 1 ? currentOpacity : undefined, startTime, endTime, eventId }
    } else if (currentTool === 'arrow') {
      if (previewStroke.length < 2) return
      finalStroke = { tool: 'arrow', points: previewStroke, color: currentColor, width: currentWidth, opacity: currentOpacity < 1 ? currentOpacity : undefined, startTime, endTime, eventId }
    } else if (currentTool === 'circle' || currentTool === 'circle-center') {
      if (previewStroke.length < 2) return
      finalStroke = { tool: 'circle', points: previewStroke, color: currentColor, width: currentWidth, opacity: currentOpacity < 1 ? currentOpacity : undefined, startTime, endTime, eventId }
    } else if (currentTool === 'rectangle') {
      if (previewStroke.length < 2) return
      finalStroke = { tool: 'rectangle', points: previewStroke, color: currentColor, width: currentWidth, opacity: currentOpacity < 1 ? currentOpacity : undefined, startTime, endTime, eventId }
    } else if (currentTool === 'spotlight') {
      if (previewStroke.length < 2) return
      finalStroke = { tool: 'spotlight', points: previewStroke, color: currentColor, width: currentWidth, startTime, endTime, eventId }
    }

    if (finalStroke) {
      redoStack = []
      strokes = [...strokes, finalStroke]
      drawVersion++
    }

    previewStroke = []
    currentStroke = []
    startPoint = null
    draw()
  }

  function handleDblClick(e: MouseEvent) {
    if (currentTool === 'polygon' && polygonPoints.length >= 3) {
      const { startTime, endTime, eventId } = getStrokeTimes()
      const stroke: DrawingStroke = {
        tool: 'polygon',
        points: [...polygonPoints],
        color: currentColor,
        width: currentWidth,
        opacity: currentOpacity < 1 ? currentOpacity : undefined,
        startTime, endTime, eventId,
      }
      redoStack = []
      strokes = [...strokes, stroke]
      polygonPoints = []
      drawVersion++
    }
  }

  function commitText() {
    if (!textInputPos || !textInputValue.trim()) {
      textInputPos = null
      textInputValue = ''
      return
    }
    const { startTime, endTime, eventId } = getStrokeTimes()
    const stroke: DrawingStroke = {
      tool: 'text',
      points: [textInputPos],
      color: currentColor,
      width: currentWidth,
      text: textInputValue.trim(),
      opacity: currentOpacity < 1 ? currentOpacity : undefined,
      startTime, endTime, eventId,
    }
    redoStack = []
    strokes = [...strokes, stroke]
    textInputPos = null
    textInputValue = ''
    drawVersion++
  }

  function draw(overrideTime?: number) {
    if (!canvasEl || !videoEl) return
    const rect = videoEl.getBoundingClientRect()
    const w = rect.width
    const h = rect.height
    ctx = canvasEl.getContext('2d')
    if (!ctx) return

    ctx.clearRect(0, 0, w, h)

    const now = overrideTime ?? $currentTime
    const spotlights: { stroke: DrawingStroke; alpha: number }[] = []
    for (let i = 0; i < strokes.length; i++) {
      const stroke = strokes[i]
      if ($activeEventId && stroke.eventId && stroke.eventId !== $activeEventId) continue
      let alpha = 1
      const st = stroke.startTime
      const et = stroke.endTime
      if (st !== undefined && now < st) continue
      if (et !== undefined && now > et) continue
      if (alpha <= 0) continue
      if (stroke.tool === 'spotlight') {
        spotlights.push({ stroke, alpha })
      } else {
        drawStroke(ctx, stroke, w, h, alpha * globalLayerOpacity)
      }
    }

    if (spotlights.length > 0) {
      const maxAlpha = Math.max(...spotlights.map(s => s.alpha))
      ctx.save()
      ctx.globalAlpha = maxAlpha * 0.5 * globalLayerOpacity
      ctx.fillStyle = '#000000'
      ctx.fillRect(0, 0, w, h)
      ctx.globalCompositeOperation = 'destination-out'
      for (const { stroke, alpha: fadeAlpha } of spotlights) {
        const cx = stroke.points[0].x * w, cy = stroke.points[0].y * h
        const px = stroke.points[1].x * w, py = stroke.points[1].y * h
        const r = Math.sqrt((px - cx) ** 2 + (py - cy) ** 2)
        ctx.globalAlpha = fadeAlpha
        ctx.beginPath()
        ctx.arc(cx, cy, Math.max(r, 10), 0, Math.PI * 2)
        ctx.fill()
      }
      ctx.restore()
    }

    if (selectedStrokeIdx !== null && strokes[selectedStrokeIdx]) {
      drawSelectionHandles(ctx, strokes[selectedStrokeIdx], w, h)
    }

    if (previewStroke.length >= 2 && startPoint && currentTool !== 'eraser' && currentTool !== 'select') {
      const temp: DrawingStroke = { tool: currentTool as DrawingStroke['tool'], points: previewStroke, color: currentColor, width: currentWidth, opacity: currentOpacity < 1 ? currentOpacity : undefined }
      drawStroke(ctx, temp, w, h, 0.5)
    }

    if (currentTool === 'polygon' && polygonPoints.length > 0) {
      drawPolygonPreview(ctx, polygonPoints, previewStroke, w, h)
    }

    if (currentTool === 'curved-arrow' && arrowPts.length === 1 && previewStroke.length >= 2) {
      drawCurvedArrowPreview(ctx, arrowPts[0], previewStroke[1], w, h, 0.5)
    }

    if (currentTool === 'angle' && anglePoints.length > 0) {
      drawAnglePreview(ctx, anglePoints, previewStroke, w, h)
    }
  }

  function drawSelectionHandles(c: CanvasRenderingContext2D, stroke: DrawingStroke, w: number, h: number) {
    c.save()
    c.strokeStyle = '#00ffff'
    c.lineWidth = 1
    c.setLineDash([4, 4])
    let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity
    for (const p of stroke.points) {
      const px = p.x * w, py = p.y * h
      if (px < minX) minX = px
      if (py < minY) minY = py
      if (px > maxX) maxX = px
      if (py > maxY) maxY = py
    }
    const pad = 4
    c.strokeRect(minX - pad, minY - pad, maxX - minX + pad * 2, maxY - minY + pad * 2)
    c.setLineDash([])
    // corner handles
    c.fillStyle = '#00ffff'
    const hs = 4
    for (const p of [{ x: minX, y: minY }, { x: maxX, y: minY }, { x: minX, y: maxY }, { x: maxX, y: maxY }]) {
      c.fillRect(p.x - hs, p.y - hs, hs * 2, hs * 2)
    }
    c.restore()
  }

  function drawPolygonPreview(c: CanvasRenderingContext2D, pts: DrawingPoint[], preview: DrawingPoint[], w: number, h: number) {
    c.save()
    c.strokeStyle = currentColor
    c.lineWidth = currentWidth
    c.globalAlpha = 0.5
    c.setLineDash([4, 4])
    c.beginPath()
    c.moveTo(pts[0].x * w, pts[0].y * h)
    for (let i = 1; i < pts.length; i++) c.lineTo(pts[i].x * w, pts[i].y * h)
    if (preview.length >= 2) c.lineTo(preview[1].x * w, preview[1].y * h)
    c.stroke()
    c.setLineDash([])
    c.restore()
  }

  function drawCurvedArrowPreview(c: CanvasRenderingContext2D, start: DrawingPoint, end: DrawingPoint, w: number, h: number, alpha: number) {
    const mid = { x: (start.x + end.x) / 2, y: (start.y + end.y) / 2 }
    const dx = end.x - start.x, dy = end.y - start.y
    const perpX = -dy * 0.3, perpY = dx * 0.3
    const cp = { x: mid.x + perpX, y: mid.y + perpY }
    const temp: DrawingStroke = { tool: 'curved-arrow', points: [start, cp, end], color: currentColor, width: currentWidth }
    drawStroke(c, temp, w, h, alpha)
  }

  function drawAnglePreview(c: CanvasRenderingContext2D, pts: DrawingPoint[], preview: DrawingPoint[], w: number, h: number) {
    if (pts.length === 0) return
    c.save()
    c.strokeStyle = currentColor
    c.lineWidth = currentWidth
    c.globalAlpha = 0.5
    c.setLineDash([4, 4])
    const v = pts[0]
    c.beginPath()
    c.moveTo(v.x * w, v.y * h)
    const next = pts.length >= 2 ? pts[1] : (preview.length >= 2 ? preview[1] : null)
    if (next) c.lineTo(next.x * w, next.y * h)
    c.stroke()
    c.beginPath()
    c.moveTo(v.x * w, v.y * h)
    const next2 = pts.length >= 3 ? pts[2] : (preview.length >= 2 && pts.length >= 2 ? preview[1] : null)
    if (next2) c.lineTo(next2.x * w, next2.y * h)
    c.stroke()
    c.setLineDash([])
    c.restore()
  }

  function drawStroke(
    c: CanvasRenderingContext2D,
    stroke: DrawingStroke,
    w: number,
    h: number,
    alpha = 1
  ) {
    if (stroke.points.length < 1) return
    if (stroke.tool !== 'text' && stroke.points.length < 2 && stroke.tool !== 'spotlight') return
    c.save()
    c.globalAlpha = alpha * (stroke.opacity ?? 1)
    c.strokeStyle = stroke.color
    c.lineWidth = stroke.width
    c.lineCap = 'round'
    c.lineJoin = 'round'
    c.fillStyle = stroke.color

    if (stroke.tool === 'pen' || stroke.tool === 'highlighter') {
      c.beginPath()
      c.moveTo(stroke.points[0].x * w, stroke.points[0].y * h)
      for (let i = 1; i < stroke.points.length; i++) {
        c.lineTo(stroke.points[i].x * w, stroke.points[i].y * h)
      }
      c.stroke()
    } else if (stroke.tool === 'line') {
      c.beginPath()
      c.moveTo(stroke.points[0].x * w, stroke.points[0].y * h)
      c.lineTo(stroke.points[1].x * w, stroke.points[1].y * h)
      c.stroke()
    } else if (stroke.tool === 'arrow') {
      const x1 = stroke.points[0].x * w, y1 = stroke.points[0].y * h
      const x2 = stroke.points[1].x * w, y2 = stroke.points[1].y * h
      c.beginPath()
      c.moveTo(x1, y1)
      c.lineTo(x2, y2)
      c.stroke()
      const angle = Math.atan2(y2 - y1, x2 - x1)
      const headLen = Math.max(12, stroke.width * 4)
      c.beginPath()
      c.moveTo(x2, y2)
      c.lineTo(x2 - headLen * Math.cos(angle - Math.PI / 6), y2 - headLen * Math.sin(angle - Math.PI / 6))
      c.lineTo(x2 - headLen * Math.cos(angle + Math.PI / 6), y2 - headLen * Math.sin(angle + Math.PI / 6))
      c.closePath()
      c.fill()
    } else if (stroke.tool === 'curved-arrow') {
      if (stroke.points.length < 3) return
      const x1 = stroke.points[0].x * w, y1 = stroke.points[0].y * h
      const cx = stroke.points[1].x * w, cy = stroke.points[1].y * h
      const x2 = stroke.points[2].x * w, y2 = stroke.points[2].y * h
      c.beginPath()
      c.moveTo(x1, y1)
      c.quadraticCurveTo(cx, cy, x2, y2)
      c.stroke()
      const angle = Math.atan2(y2 - cy, x2 - cx)
      const headLen = Math.max(12, stroke.width * 4)
      c.beginPath()
      c.moveTo(x2, y2)
      c.lineTo(x2 - headLen * Math.cos(angle - Math.PI / 6), y2 - headLen * Math.sin(angle - Math.PI / 6))
      c.lineTo(x2 - headLen * Math.cos(angle + Math.PI / 6), y2 - headLen * Math.sin(angle + Math.PI / 6))
      c.closePath()
      c.fill()
    } else if (stroke.tool === 'circle') {
      const cx = stroke.points[0].x * w, cy = stroke.points[0].y * h
      const px = stroke.points[1].x * w, py = stroke.points[1].y * h
      const r = Math.sqrt((px - cx) ** 2 + (py - cy) ** 2)
      c.beginPath()
      c.arc(cx, cy, r, 0, Math.PI * 2)
      c.stroke()
    } else if (stroke.tool === 'rectangle') {
      const x1 = stroke.points[0].x * w, y1 = stroke.points[0].y * h
      const x2 = stroke.points[1].x * w, y2 = stroke.points[1].y * h
      c.strokeRect(Math.min(x1, x2), Math.min(y1, y2), Math.abs(x2 - x1), Math.abs(y2 - y1))
    } else if (stroke.tool === 'spotlight') {
      const cx = stroke.points[0].x * w, cy = stroke.points[0].y * h
      const px = stroke.points[1].x * w, py = stroke.points[1].y * h
      const r = Math.sqrt((px - cx) ** 2 + (py - cy) ** 2)
      c.save()
      c.globalAlpha = 0.5 * (stroke.opacity ?? 1)
      c.fillStyle = '#000000'
      c.beginPath()
      c.rect(0, 0, w, h)
      c.arc(cx, cy, Math.max(r, 10), 0, Math.PI * 2, true)
      c.fill()
      c.restore()
    } else if (stroke.tool === 'polygon') {
      if (stroke.points.length < 2) return
      c.beginPath()
      c.moveTo(stroke.points[0].x * w, stroke.points[0].y * h)
      for (let i = 1; i < stroke.points.length; i++) {
        c.lineTo(stroke.points[i].x * w, stroke.points[i].y * h)
      }
      c.closePath()
      c.save()
      c.globalAlpha = 0.2
      c.fillStyle = stroke.color
      c.fill()
      c.restore()
      c.stroke()
    } else if (stroke.tool === 'angle') {
      if (stroke.points.length < 3) return
      const vx = stroke.points[0].x * w, vy = stroke.points[0].y * h
      const ax = stroke.points[1].x * w, ay = stroke.points[1].y * h
      const bx = stroke.points[2].x * w, by = stroke.points[2].y * h
      c.beginPath()
      c.moveTo(vx, vy); c.lineTo(ax, ay); c.stroke()
      c.beginPath()
      c.moveTo(vx, vy); c.lineTo(bx, by); c.stroke()
      const a1 = Math.atan2(ay - vy, ax - vx)
      const a2 = Math.atan2(by - vy, bx - vx)
      const rArc = Math.min(dist(stroke.points[0], stroke.points[1]), dist(stroke.points[0], stroke.points[2])) * Math.min(w, h) * 0.3
      const startA = Math.min(a1, a2), endA = Math.max(a1, a2)
      c.beginPath()
      c.arc(vx, vy, rArc, startA, endA)
      c.stroke()
      let angleDeg = Math.round(Math.abs((a2 - a1) * 180 / Math.PI))
      if (angleDeg > 180) angleDeg = 360 - angleDeg
      const midA = (startA + endA) / 2
      const labelR = rArc + 16
      c.font = 'bold 14px sans-serif'
      c.fillStyle = stroke.color
      c.textAlign = 'center'
      c.textBaseline = 'middle'
      c.fillText(`${angleDeg}°`, vx + Math.cos(midA) * labelR, vy + Math.sin(midA) * labelR)
    } else if (stroke.tool === 'text') {
      if (!stroke.text) return
      const px = stroke.points[0].x * w, py = stroke.points[0].y * h
      const fontSize = Math.max(14, stroke.width * 5)
      c.font = `bold ${fontSize}px sans-serif`
      c.textBaseline = 'top'
      const lines = stroke.text.split('\n')
      for (let i = 0; i < lines.length; i++) {
        c.fillText(lines[i], px, py + i * (fontSize + 4))
      }
    }

    c.restore()
  }

  function undo() {
    if (strokes.length === 0) return
    redoStack = [...redoStack, [...strokes]]
    strokes = strokes.slice(0, -1)
    if (selectedStrokeIdx !== null && selectedStrokeIdx >= strokes.length) selectedStrokeIdx = null
    drawVersion++
  }

  function redo() {
    if (redoStack.length === 0) return
    const prev = redoStack[redoStack.length - 1]
    redoStack = redoStack.slice(0, -1)
    strokes = [...prev]
    drawVersion++
  }

  function deleteSelected() {
    if (selectedStrokeIdx === null) return
    redoStack = []
    strokes = strokes.filter((_, i) => i !== selectedStrokeIdx)
    selectedStrokeIdx = null
    drawVersion++
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Delete' || e.key === 'Backspace') {
      if (textInputPos) return
      deleteSelected()
      e.preventDefault()
    }
    if ((e.ctrlKey || e.metaKey) && e.key === 'z') {
      if (e.shiftKey) { redo(); e.preventDefault() }
      else { undo(); e.preventDefault() }
    }
    if (textInputPos) return
    const toolMap: Record<string, string> = {
      'p': 'pen', 'h': 'highlighter', 'l': 'line', 'a': 'arrow',
      'c': 'curved-arrow', 'o': 'circle', 'r': 'rectangle',
      's': 'spotlight', 'g': 'polygon', 'n': 'angle',
      't': 'text', 'e': 'eraser', 'v': 'select',
    }
    const tool = toolMap[e.key.toLowerCase()]
    if (tool && !e.ctrlKey && !e.metaKey && !e.altKey) {
      currentTool = tool as DrawingStroke['tool'] | 'eraser' | 'select'
      polygonPoints = []; anglePoints = []; arrowPts = []; textInputPos = null
      e.preventDefault()
    }
  }

  async function clearAll() {
    if (strokes.length === 0) return
    if (!await dialogConfirm('¿Borrar todos los dibujos?')) return
    redoStack = []
    strokes = []
    selectedStrokeIdx = null
    resizeHandle = null
    resizeOrigBounds = null
    drawVersion++
  }

  function handleSave() {
    onSave(strokes)
    onClose()
  }

  function handleClose() {
    onClose()
  }

  function getVideoDisplayRect() {
    const vw = videoEl!.videoWidth
    const vh = videoEl!.videoHeight
    const rect = videoEl!.getBoundingClientRect()
    const elW = rect.width
    const elH = rect.height
    const videoAspect = vw / vh
    const elAspect = elW / elH
    if (videoAspect > elAspect) {
      const drawH = elW / videoAspect
      return { drawW: elW, drawH, offsetX: 0, offsetY: (elH - drawH) / 2, elW, elH }
    } else {
      const drawW = elH * videoAspect
      return { drawW, drawH: elH, offsetX: (elW - drawW) / 2, offsetY: 0, elW, elH }
    }
  }

  // ── Export ──

  async function exportCurrentFrame() {
    if (!canvasEl || !videoEl) return
    if (!get(hasFullAccess)) return
    const path = await save({ filters: [{ name: 'PNG', extensions: ['png'] }] })
    if (!path) return

    const vw = videoEl.videoWidth
    const vh = videoEl.videoHeight
    if (!vw || !vh) return

    const { offsetX, offsetY, drawW, drawH } = getVideoDisplayRect()

    const tempCanvas = document.createElement('canvas')
    tempCanvas.width = vw
    tempCanvas.height = vh
    const tempCtx = tempCanvas.getContext('2d')
    if (!tempCtx) return

    const dpr = window.devicePixelRatio || 1
    tempCtx.drawImage(videoEl, 0, 0, vw, vh)
    tempCtx.drawImage(canvasEl, offsetX * dpr, offsetY * dpr, drawW * dpr, drawH * dpr, 0, 0, vw, vh)

    const dataUrl = tempCanvas.toDataURL('image/png')
    const base64 = dataUrl.split(',')[1]
    try {
      await invoke('write_base64_file', { path, base64 })
    } catch (e) {
      console.error('Export frame failed:', e)
    }
  }

  async function exportVideoWithDrawings() {
    if (!canvasEl || !videoEl) return
    if (!get(hasFullAccess)) return
    const vp = $videoPath
    if (!vp) return

    const vw = videoEl.videoWidth
    const vh = videoEl.videoHeight
    if (!vw || !vh) return

    const outputPath = await save({ filters: [{ name: 'MP4', extensions: ['mp4'] }] })
    if (!outputPath) return

    const dur = $videoDuration
    if (!dur || dur <= 0) return

    const tempDir = await invoke<string>('get_app_temp_dir')

    try {
      // Determine event range for trimming
      const aeId = $activeEventId
      let eventStart = 0
      let eventEnd = dur
      if (aeId) {
        const ev = $filteredEvents.find(e => e.id === aeId)
        if (ev) {
          eventStart = ev.start_time
          eventEnd = ev.end_time
        }
      }

      // Collect time boundaries within event range (no fade for export — sharp transitions)
      const boundarySet = new Set<number>()
      boundarySet.add(eventStart)
      boundarySet.add(eventEnd)
      for (const s of strokes) {
        if ($activeEventId && s.eventId && s.eventId !== $activeEventId) continue
        const st = s.startTime !== undefined ? Math.max(s.startTime, eventStart) : eventStart
        const et = s.endTime !== undefined ? Math.min(s.endTime, eventEnd) : eventEnd
        if (st < eventEnd && et > eventStart) {
          boundarySet.add(Math.round(st * 10) / 10)
          boundarySet.add(Math.round(et * 10) / 10)
        }
      }
      const times = [...boundarySet].filter(t => t >= eventStart && t <= eventEnd).sort((a, b) => a - b)

       // Single video-resolution canvas
       const outCanvas = document.createElement('canvas')
       outCanvas.width = vw
       outCanvas.height = vh
       const outCtx = outCanvas.getContext('2d')
       if (!outCtx) throw new Error('No se pudo crear el canvas de renderizado')

        interface Segment { overlay_path: string; start_time: number; end_time: number }
        const segments: Segment[] = []
        let segIndex = 0

        const { offsetX, offsetY, drawW, drawH, elW, elH } = getVideoDisplayRect()
        const vidScaleX = vw / drawW
        const vidScaleY = vh / drawH

        function projectToVideo(stroke: DrawingStroke): DrawingStroke {
          const pts = stroke.points.map(p => ({
            x: (p.x * elW - offsetX) * vidScaleX / vw,
            y: (p.y * elH - offsetY) * vidScaleY / vh,
          }))
          return { ...stroke, points: pts }
        }

        for (let i = 0; i < times.length - 1; i++) {
          const segStart = times[i]
          const segEnd = times[i + 1]
          if (segEnd - segStart < 0.05) continue
          const mid = (segStart + segEnd) / 2

          const hasStrokes = strokes.some(s => {
            if ($activeEventId && s.eventId && s.eventId !== $activeEventId) return false
            const st = s.startTime ?? 0
            const et = s.endTime ?? Infinity
            return st <= mid && et >= mid
          })
          if (!hasStrokes) continue

          outCtx.clearRect(0, 0, vw, vh)

          const activeSpotlights: { projected: DrawingStroke; alpha: number }[] = []

          for (const s of strokes) {
            if ($activeEventId && s.eventId && s.eventId !== $activeEventId) continue
            const st = s.startTime ?? 0
            const et = s.endTime ?? Infinity
            if (st > mid || et < mid) continue

            let alpha = 1
            if (st <= mid && mid < st + 0.2) {
              alpha = (mid - st) / 0.2
              if (alpha < 0.05) alpha = 0.05
            }
            if (et >= mid && mid > et - 0.2) {
              alpha = Math.min(alpha, Math.max(0, (et - mid) / 0.2))
            }
            if (alpha <= 0) continue

            const projected = projectToVideo(s)
            if (s.tool === 'spotlight') {
              activeSpotlights.push({ projected, alpha })
            } else {
              drawStroke(outCtx, projected, vw, vh, alpha * globalLayerOpacity)
            }
          }

          if (activeSpotlights.length > 0) {
            const maxAlpha = Math.max(...activeSpotlights.map(s => s.alpha))
            outCtx.save()
            outCtx.globalAlpha = maxAlpha * 0.5 * globalLayerOpacity
            outCtx.fillStyle = '#000000'
            outCtx.fillRect(0, 0, vw, vh)
            outCtx.globalCompositeOperation = 'destination-out'
            for (const { projected, alpha: fadeAlpha } of activeSpotlights) {
              const cx = projected.points[0].x * vw, cy = projected.points[0].y * vh
              const px = projected.points[1].x * vw, py = projected.points[1].y * vh
              const r = Math.sqrt((px - cx) ** 2 + (py - cy) ** 2)
              outCtx.globalAlpha = fadeAlpha
              outCtx.beginPath()
              outCtx.arc(cx, cy, Math.max(r, 10), 0, Math.PI * 2)
              outCtx.fill()
            }
            outCtx.restore()
          }

          const blob = await new Promise<Blob>((resolve, reject) => {
            outCanvas.toBlob(b => {
              if (b) resolve(b)
              else reject(new Error('toBlob devolvió null'))
            }, 'image/png')
          })
          const buf = await blob.arrayBuffer()
          const bytes = new Uint8Array(buf)
          const chunkSize = 0x8000
          let binary = ''
          for (let j = 0; j < bytes.length; j += chunkSize) {
            binary += String.fromCharCode(...bytes.subarray(j, j + chunkSize))
          }
          const base64 = btoa(binary)
          const segPath = await join(tempDir, `drawing_overlay_${projectId}_seg${segIndex++}.png`)
          await invoke('write_base64_file', { path: segPath, base64 })
          segments.push({ overlay_path: segPath, start_time: Math.max(0, segStart - eventStart), end_time: Math.max(0, segEnd - eventStart) })
        }

      if (segments.length === 0) {
        alert('No hay dibujos que exportar en el rango de tiempo del evento.')
        return
      }

      const TIMEOUT_MS = 120_000
      const result = await Promise.race([
        invoke<string>('export_video_overlay_segments', {
          videoPath: vp,
          overlays: segments,
          outputPath,
          videoStartTime: eventStart,
          videoEndTime: eventEnd,
          outputWidth: vw,
          outputHeight: vh,
        }),
        new Promise<never>((_, reject) =>
          setTimeout(() => reject(new Error('La exportación excedió el tiempo límite (2 min).')), TIMEOUT_MS)
        ),
      ])

      alert('Video exportado correctamente.')
    } catch (e) {
      console.error('Export video failed:', e)
      alert(`Error al exportar video: ${e}`)
    }
  }

  function timelinePointerDown(e: PointerEvent) {
    if (!canvasEl || !videoEl) return
    const rect = canvasEl.getBoundingClientRect()
    const tlRect = getTimelineRect()
    if (!tlRect) return
    const tx = e.clientX - tlRect.left
    const tw = tlRect.width
    const range = zoomEnd - zoomStart
    if (range <= 0) return

    for (let i = strokes.length - 1; i >= 0; i--) {
      const s = strokes[i]
      const st = Math.max(s.startTime ?? zoomStart, zoomStart)
      const et = Math.min(s.endTime ?? zoomEnd, zoomEnd)
      const lx = ((st - zoomStart) / range) * tw
      const rx = ((et - zoomStart) / range) * tw
      if (Math.abs(tx - lx) < 6) {
        timelineDragType = 'start'
        timelineDragIdx = i
        ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
        return
      }
      if (Math.abs(tx - rx) < 6) {
        timelineDragType = 'end'
        timelineDragIdx = i
        ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
        return
      }
      if (tx >= lx + 6 && tx <= rx - 6) {
        timelineDragType = 'move'
        timelineDragIdx = i
        ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
        selectedStrokeIdx = i
        drawVersion++
        return
      }
    }
    // Click on empty timeline area — seek and start drag
    timelineSeeking = true
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
    const t = Math.max(zoomStart, Math.min(zoomEnd, zoomStart + (tx / tw) * range))
    videoEl.currentTime = Math.round(t * 10) / 10
  }

  function timelinePointerMove(e: PointerEvent) {
    if ((timelineDragIdx === null || !timelineDragType) && !timelineSeeking) return
    if (!canvasEl || !videoEl) return
    const tlRect = getTimelineRect()
    if (!tlRect) return
    const tx = e.clientX - tlRect.left
    const tw = tlRect.width
    const range = zoomEnd - zoomStart
    if (range <= 0) return
    let t = Math.max(zoomStart, Math.min(zoomEnd, zoomStart + (tx / tw) * range))
    t = Math.round(t * 10) / 10

    videoEl.currentTime = t

    if (timelineDragIdx === null || !timelineDragType) return
    const idx = timelineDragIdx
    strokes = strokes.map((s, i) => {
      if (i !== idx) return s
      const st = s.startTime ?? zoomStart
      const et = s.endTime ?? zoomEnd
      if (timelineDragType === 'start') return { ...s, startTime: Math.min(Math.max(t, zoomStart), et - 0.1) }
      if (timelineDragType === 'end') return { ...s, endTime: Math.max(Math.min(t, zoomEnd), st + 0.1) }
      if (timelineDragType === 'move') {
        const dur = et - st
        const newSt = Math.max(zoomStart, Math.min(t, zoomEnd - dur))
        return { ...s, startTime: newSt, endTime: Math.min(newSt + dur, zoomEnd) }
      }
      return s
    })
    drawVersion++
  }

  function timelinePointerUp() {
    timelineDragType = null
    timelineDragIdx = null
    timelineSeeking = false
  }

  function getTimelineRect(): DOMRect | null {
    const el = document.querySelector('.drawing-timeline')
    if (!el) return null
    return el.getBoundingClientRect()
  }

  function formatTime(sec: number): string {
    const m = Math.floor(sec / 60)
    const s = Math.floor(sec % 60)
    return `${m}:${s.toString().padStart(2, '0')}`
  }

  const colors = ['#ff0000', '#00ff00', '#0000ff', '#ffff00', '#ff00ff', '#00ffff', '#000000']

  const toolList = ['pen', 'highlighter', 'line', 'arrow', 'curved-arrow', 'circle', 'rectangle', 'spotlight', 'polygon', 'angle', 'text', 'eraser', 'select'] as const

  const toolLabels: Record<string, string> = {
    pen: '✏️', highlighter: '🖍️', line: '╱', arrow: '→', 'curved-arrow': '↝',
    circle: '○', rectangle: '▭', spotlight: '◎', polygon: '⬠', angle: '∠',
    text: 'T', eraser: '🧹', select: '⊞',
  }

  $effect(() => {
    $currentTime
    drawVersion
    if (canvasEl && videoEl) draw()
  })

  $effect(() => {
    if (enabled && canvasEl && videoEl) {
      resize()
      ro = new ResizeObserver(() => resize())
      ro.observe(videoEl)
      return () => {
        ro?.disconnect()
        ro = null
      }
    }
  })

  $effect(() => {
    const aeId = $activeEventId
    if (aeId) {
      const ev = $filteredEvents.find(e => e.id === aeId)
      if (ev) {
        zoomStart = ev.start_time
        zoomEnd = ev.end_time
      }
    } else {
      const dur = $videoDuration
      if (dur > 0) {
        zoomStart = 0
        zoomEnd = dur
      }
    }
  })

  function zoomIn() {
    const dur = $videoDuration
    if (dur <= 0) return
    const center = (zoomStart + zoomEnd) / 2
    const range = zoomEnd - zoomStart
    const newRange = Math.max(range / 2, 1)
    zoomStart = Math.max(0, center - newRange / 2)
    zoomEnd = Math.min(dur, center + newRange / 2)
    if (zoomEnd - zoomStart < newRange) {
      if (zoomStart === 0) zoomEnd = Math.min(dur, newRange)
      else zoomStart = Math.max(0, zoomEnd - newRange)
    }
  }

  function zoomOut() {
    const dur = $videoDuration
    if (dur <= 0) return
    const center = (zoomStart + zoomEnd) / 2
    const range = zoomEnd - zoomStart
    const newRange = Math.min(range * 2, dur)
    zoomStart = Math.max(0, center - newRange / 2)
    zoomEnd = Math.min(dur, center + newRange / 2)
    if (zoomEnd - zoomStart < newRange) {
      if (zoomStart === 0) zoomEnd = dur
      else zoomStart = 0
    }
  }

  function zoomFit() {
    const aeId = $activeEventId
    if (aeId) {
      const ev = $filteredEvents.find(e => e.id === aeId)
      if (ev) {
        zoomStart = ev.start_time
        zoomEnd = ev.end_time
        return
      }
    }
    zoomStart = 0
    zoomEnd = $videoDuration
  }
</script>

<svelte:window onkeydown={handleKeydown} ondblclick={handleDblClick} />

<div class="absolute inset-0 z-20" class:pointer-events-none={!enabled}>
  {#if enabled}
    {#if $activeEventId}
      {@const ev = $filteredEvents.find(e => e.id === $activeEventId)}
      <div class="absolute top-2 left-1/2 -translate-x-1/2 z-50 flex items-center gap-2 px-3 py-1 bg-primary-dark/80 text-content-inverse text-[10px] rounded-full pointer-events-none">
        <span class="font-semibold uppercase tracking-wide">✏️ Dibujo en evento</span>
        {#if ev}
          <span class="w-1.5 h-1.5 rounded-full inline-block" style="background:{ev.color}"></span>
          <span class="truncate max-w-[120px]">{ev.label}</span>
        {/if}
      </div>
    {/if}
    <canvas
      bind:this={canvasEl}
      class="absolute inset-0 cursor-crosshair"
      class:pointer-events-none={!enabled}
      onpointerdown={handlePointerDown}
      onpointermove={handlePointerMove}
      onpointerup={handlePointerUp}
      style="touch-action: none;"
    ></canvas>

    {#if textInputPos}
      <div
        class="absolute z-40"
        style="left: {textInputPos.x * 100}%; top: {textInputPos.y * 100}%; transform: translate(-50%, -50%);"
      >
        <input
          type="text"
          bind:value={textInputValue}
          onkeydown={(e) => { if (e.key === 'Enter') commitText(); if (e.key === 'Escape') { textInputPos = null; textInputValue = '' } }}
          onblur={commitText}
          class="px-2 py-1 bg-surface-alt border border-blue-500 rounded text-content text-sm outline-none min-w-[120px]"
          placeholder="Escribe..."
        />
      </div>
    {/if}

    <div class="absolute top-2 left-2 flex flex-col gap-1 z-30 max-h-[80vh] overflow-y-auto">
      <div class="flex flex-wrap gap-1 bg-surface-alt/90 rounded-lg p-1.5 max-w-[200px]">
        {#each toolList as tool}
          <button
            onclick={() => { currentTool = tool; polygonPoints = []; anglePoints = []; arrowPts = []; textInputPos = null }}
            class="w-8 h-8 flex items-center justify-center rounded text-xs"
            class:bg-primary={currentTool === tool}
            class:bg-surface-raised={currentTool !== tool}
            class:text-content-inverse={currentTool === tool}
            class:text-content-secondary={currentTool !== tool}
            title={tool}
          >
            {toolLabels[tool]}
          </button>
        {/each}
      </div>
      <div class="flex gap-1 bg-surface-alt/90 rounded-lg p-1.5 items-center flex-wrap">
        {#each colors as c}
          <button
            onclick={() => currentColor = c}
            class="w-6 h-6 rounded-full border-2"
            class:border-white={currentColor === c}
            class:border-transparent={currentColor !== c}
            style="background: {c};"
            aria-label="Color {c}"
          ></button>
        {/each}
        <input
          type="color"
          bind:value={currentColor}
          class="w-6 h-6 rounded border-0 cursor-pointer"
          aria-label="Color personalizado"
        />
      </div>
      <div class="flex gap-1 bg-surface-alt/90 rounded-lg p-1.5 items-center">
        <span class="text-[10px] text-content-dim px-1">{currentWidth}px</span>
        <input
          type="range"
          min="1"
          max="10"
          bind:value={currentWidth}
          class="w-16 h-1 accent-primary"
        />
      </div>
      <div class="flex gap-1 bg-surface-alt/90 rounded-lg p-1.5 items-center">
        <span class="text-[10px] text-content-dim px-1">Op: {Math.round(currentOpacity * 100)}%</span>
        <input
          type="range"
          min="10"
          max="100"
          bind:value={currentOpacity}
          class="w-16 h-1 accent-primary"
          step="5"
        />
      </div>
      <div class="flex gap-1 bg-surface-alt/90 rounded-lg p-1.5 items-center">
        <span class="text-[10px] text-content-dim px-1">Layer: {Math.round(globalLayerOpacity * 100)}%</span>
        <input
          type="range"
          min="0"
          max="100"
          bind:value={globalLayerOpacity}
          class="w-16 h-1 accent-primary"
          step="5"
        />
      </div>
      {#if selectedStrokeIdx !== null}
        <div class="flex gap-1 bg-surface-alt/90 rounded-lg p-1.5 items-center">
          <button onclick={deleteSelected} class="px-2 py-0.5 bg-red-700 hover:bg-red-600 text-content-inverse text-xs rounded">
            🗑 Eliminar
          </button>
        </div>
      {/if}
    </div>

    <div class="absolute top-2 right-2 flex flex-col gap-1 z-30">
      <button
        onclick={undo}
        disabled={strokes.length === 0}
        class="px-2 py-1 bg-surface-alt/90 hover:bg-surface-raised disabled:opacity-40 text-content text-xs rounded-lg transition-colors"
        title="Deshacer (Ctrl+Z)"
      >
        Deshacer
      </button>
      <button
        onclick={redo}
        disabled={redoStack.length === 0}
        class="px-2 py-1 bg-surface-alt/90 hover:bg-surface-raised disabled:opacity-40 text-content text-xs rounded-lg transition-colors"
        title="Rehacer (Ctrl+Shift+Z)"
      >
        Rehacer
      </button>
      <button
        onclick={clearAll}
        disabled={strokes.length === 0}
        class="px-2 py-1 bg-red-700 hover:bg-red-600 disabled:opacity-40 text-content-inverse text-xs rounded-lg transition-colors"
      >
        Borrar Todo
      </button>
    </div>

    {#if $videoDuration > 0}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div
        class="drawing-timeline absolute bottom-12 left-2 right-2 h-8 bg-surface-alt/80 rounded-lg z-30 cursor-pointer overflow-hidden"
        onpointerdown={timelinePointerDown}
        onpointermove={timelinePointerMove}
        onpointerup={timelinePointerUp}
      >
        {#each strokes as stroke, i}
          {#if !($activeEventId && stroke.eventId && stroke.eventId !== $activeEventId)}
          {@const st = Math.max(stroke.startTime ?? 0, zoomStart)}
          {@const et = Math.min(stroke.endTime ?? $videoDuration, zoomEnd)}
          {@const range = zoomEnd - zoomStart}
          {@const leftPct = range > 0 ? ((st - zoomStart) / range) * 100 : 0}
          {@const widthPct = range > 0 ? ((et - st) / range) * 100 : 0}
          {#if widthPct > 0.05}
            <div
              class="absolute top-1 bottom-1 rounded cursor-grab"
              class:ring-2:ring-cyan-400={selectedStrokeIdx === i}
              style="left: {leftPct}%; width: {widthPct}%; min-width: 16px; background: {stroke.color}; opacity: 0.7;"
              title="{formatTime(st)} - {formatTime(et)}"
            >
              <div class="absolute left-0 top-0 bottom-0 w-1.5 bg-white/30 rounded-l cursor-ew-resize"></div>
              <div class="absolute right-0 top-0 bottom-0 w-1.5 bg-white/30 rounded-r cursor-ew-resize"></div>
            </div>
          {/if}
          {/if}
        {/each}
        <!-- 1-second tick marks -->
        {#each { length: Math.ceil(zoomEnd) - Math.floor(zoomStart) } as _, i}
          {@const tickTime = Math.floor(zoomStart) + i + 1}
          {#if tickTime > zoomStart && tickTime < zoomEnd}
            {@const leftPct = ((tickTime - zoomStart) / (zoomEnd - zoomStart)) * 100}
            <div class="absolute top-0 bottom-0 pointer-events-none z-0" style="left: {leftPct}%">
              <div class="w-px h-2 bg-black" style="margin-top: 2px;"></div>
              <span class="absolute text-[7px] text-black font-medium" style="top: 3px; left: 2px; white-space: nowrap;">{formatTime(tickTime)}</span>
            </div>
          {/if}
        {/each}
        <!-- current position marker -->
        <div class="absolute top-0 bottom-0 w-0.5 bg-white z-10 pointer-events-none" style="left: {zoomEnd - zoomStart > 0 ? (($currentTime - zoomStart) / (zoomEnd - zoomStart)) * 100 : 0}%;"></div>
        <!-- zoom range indicator -->
        <div class="absolute top-0.5 right-1 flex gap-0.5 z-20">
          <button onclick={(e) => { e.stopPropagation(); zoomIn() }} class="w-4 h-4 bg-surface-raised hover:bg-surface-hover text-content text-[10px] rounded leading-none flex items-center justify-center" title="Acercar">+</button>
          <button onclick={(e) => { e.stopPropagation(); zoomOut() }} class="w-4 h-4 bg-surface-raised hover:bg-surface-hover text-content text-[10px] rounded leading-none flex items-center justify-center" title="Alejar">−</button>
          <button onclick={(e) => { e.stopPropagation(); zoomFit() }} class="w-4 h-4 bg-surface-raised hover:bg-surface-hover text-content text-[10px] rounded leading-none flex items-center justify-center" title="Ajustar">⟷</button>
        </div>
        <!-- time labels -->
        <div class="absolute bottom-0 left-0 text-[8px] text-content-muted pointer-events-none">{formatTime(zoomStart)}</div>
        <div class="absolute bottom-0 right-0 text-[8px] text-content-muted pointer-events-none">{formatTime(zoomEnd)}</div>
      </div>
    {/if}

    <div class="absolute bottom-2 left-1/2 -translate-x-1/2 flex gap-2 z-30">
      <button
        onclick={exportCurrentFrame}
        class="px-3 py-1.5 bg-purple-700 hover:bg-purple-600 text-content-inverse text-xs rounded-lg transition-colors"
        title="Capturar frame actual como PNG"
      >
        📷 Frame
      </button>
      <button
        onclick={exportVideoWithDrawings}
        class="px-3 py-1.5 bg-orange-700 hover:bg-orange-600 text-content-inverse text-xs rounded-lg transition-colors"
        title="Exportar video con dibujos superpuestos"
      >
        🎬 Video
      </button>
      <button
        onclick={handleSave}
        class="px-4 py-1.5 bg-green-600 hover:bg-green-500 text-content-inverse text-sm rounded-lg font-medium transition-colors"
      >
        Guardar
      </button>
      <button
        onclick={handleClose}
        class="px-4 py-1.5 bg-surface-raised hover:bg-surface-hover text-content text-sm rounded-lg transition-colors"
      >
        Cerrar
      </button>
    </div>
  {:else}
    <canvas bind:this={canvasEl} class="absolute inset-0 pointer-events-none"></canvas>
  {/if}
</div>
