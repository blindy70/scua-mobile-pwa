import { createSyncedStore, SYNC_ACTIVE_EVENT, SYNC_SEGMENT_END, SYNC_DRAWING_OPEN } from './syncBus'

export const activeEventId = createSyncedStore<string | null>(null, SYNC_ACTIVE_EVENT)
export const segmentEndTime = createSyncedStore<number | null>(null, SYNC_SEGMENT_END)
export const drawingOpen = createSyncedStore<boolean>(false, SYNC_DRAWING_OPEN)
