import { writable } from 'svelte/store'
import { createSyncedStore, SYNC_BOTONERA_ID, SYNC_BOTONERA_BUTTONS } from './syncBus'
import type { Botonera, TagButton } from '../types'

export const selectedBotoneraId = createSyncedStore<string>('', SYNC_BOTONERA_ID)
export const botoneras = writable<Botonera[]>([])
export const currentBotoneraButtons = createSyncedStore<TagButton[]>([], SYNC_BOTONERA_BUTTONS)
