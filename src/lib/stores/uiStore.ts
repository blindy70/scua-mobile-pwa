import { createSyncedStore, SYNC_ACTIVE_EVENT, SYNC_SEGMENT_END, SYNC_DRAWING_OPEN, SYNC_FREEZE_ACTIVE, SYNC_PROJECT_STROKES, SYNC_PRESENTATION_QUEUE, SYNC_PRESENTATION_INDEX } from './syncBus'
import type { DrawingStroke } from '../types'

export const activeEventId = createSyncedStore<string | null>(null, SYNC_ACTIVE_EVENT)
export const segmentEndTime = createSyncedStore<number | null>(null, SYNC_SEGMENT_END)
export const drawingOpen = createSyncedStore<boolean>(false, SYNC_DRAWING_OPEN)
export const freezeActive = createSyncedStore<boolean>(false, SYNC_FREEZE_ACTIVE)
export const projectStrokes = createSyncedStore<DrawingStroke[]>([], SYNC_PROJECT_STROKES)
export const presentationQueue = createSyncedStore<string[] | null>(null, SYNC_PRESENTATION_QUEUE)
export const presentationIndex = createSyncedStore<number>(0, SYNC_PRESENTATION_INDEX)

/** Limpia el modo presentación por completo. */
export function stopPresentation() {
  presentationQueue.set(null)
  presentationIndex.set(0)
}
