import { writable } from 'svelte/store'
import { createSyncedStore, SYNC_PROJECT } from './syncBus'
import type { Project } from '../types'

export const currentProject = createSyncedStore<Project | null>(null, SYNC_PROJECT)
export const projects = writable<Project[]>([])
