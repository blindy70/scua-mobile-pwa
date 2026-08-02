import { invoke } from '@tauri-apps/api/core'
import { writable } from 'svelte/store'
import type { TagEvent, Project, TagButton, DetalleDef } from '../types'

interface QueuedOp {
  key: string
  run: () => Promise<void>
}

const MAX_ATTEMPTS = 3
const RETRY_DELAY_MS = 600

const queue: QueuedOp[] = []
let processing = false
let lastError = ''

export interface SaveStatus {
  failed: boolean
  retrying: boolean
  lastError: string
}

export const saveStatus = writable<SaveStatus>({
  failed: false,
  retrying: false,
  lastError: '',
})

function setStatus(patch: Partial<SaveStatus>) {
  saveStatus.update(s => ({ ...s, ...patch }))
}

function sleep(ms: number) {
  return new Promise(res => setTimeout(res, ms))
}

function enqueue(key: string, run: () => Promise<void>) {
  const idx = queue.findIndex(o => o.key === key)
  if (idx >= 0) queue.splice(idx, 1)
  queue.push({ key, run })
  void processQueue()
}

async function processQueue() {
  if (processing) return
  processing = true
  try {
    while (queue.length > 0) {
      const op = queue.shift()!
      setStatus({ retrying: true })
      let ok = false
      for (let attempt = 0; attempt < MAX_ATTEMPTS; attempt++) {
        if (attempt > 0) await sleep(RETRY_DELAY_MS)
        try {
          await op.run()
          ok = true
          break
        } catch (e) {
          if (attempt === MAX_ATTEMPTS - 1) {
            lastError = String(e)
            console.error('[SCUA] Guardado fallido tras reintentos:', e)
          } else {
            setStatus({ retrying: true, lastError: String(e) })
          }
        }
      }
      if (!ok) {
        setStatus({ failed: true, retrying: false, lastError })
      } else if (queue.length === 0) {
        setStatus({ failed: false, retrying: false, lastError: '' })
      }
    }
  } finally {
    processing = false
  }
}

export function saveEvent(event: TagEvent) {
  enqueue(`event:${event.id}`, () => invoke('add_event', { event }))
}

export function removeEventPersist(id: string) {
  enqueue(`del-event:${id}`, () => invoke('delete_event', { eventId: id }))
}

export function saveProject(proj: Project) {
  enqueue(`project:${proj.id}`, () => invoke('update_project', { project: proj }))
}

export function deleteProjectPersist(id: string) {
  enqueue(`del-project:${id}`, () => invoke('delete_project', { projectId: id }))
}

export function saveDrawing(projectId: string, strokesJson: string) {
  enqueue(`drawing:${projectId}`, () => invoke('save_drawing', { projectId, strokesJson }))
}

export function saveButtons(botoneraId: string, buttons: TagButton[]) {
  enqueue(`buttons:${botoneraId}`, () => invoke('save_buttons', { botoneraId, buttons }))
}

export function saveDetalleDefs(botoneraId: string, defs: DetalleDef[]) {
  enqueue(`detalle-defs:${botoneraId}`, () => invoke('save_detalle_defs', { botoneraId, defs }))
}

export function deleteBotoneraPersist(id: string) {
  enqueue(`del-botonera:${id}`, () => invoke('delete_botonera', { botoneraId: id }))
}

export function dismissSaveError() {
  setStatus({ failed: false, retrying: false, lastError: '' })
}

export function getPendingCount(): number {
  return queue.length + (processing ? 1 : 0)
}

export function flushQueue(timeoutMs = 8000): Promise<boolean> {
  return new Promise((resolve) => {
    const start = Date.now()
    const check = () => {
      if (queue.length === 0 && !processing) {
        resolve(true)
        return
      }
      if (Date.now() - start > timeoutMs) {
        resolve(false)
        return
      }
      setTimeout(check, 50)
    }
    check()
  })
}
