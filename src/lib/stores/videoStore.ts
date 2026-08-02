import { writable } from 'svelte/store'
import { createSyncedStore, SYNC_TIMEUPDATE, SYNC_DURATION, SYNC_PLAYING, SYNC_VIDEO_PATH } from './syncBus'

export const videoPath = createSyncedStore<string>('', SYNC_VIDEO_PATH)
export const videoDuration = createSyncedStore<number>(0, SYNC_DURATION)
export const currentTime = createSyncedStore<number>(0, SYNC_TIMEUPDATE)
export const isPlaying = createSyncedStore<boolean>(false, SYNC_PLAYING)
export const volume = writable<number>(1)
