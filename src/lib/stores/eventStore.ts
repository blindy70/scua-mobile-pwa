import { writable, derived, get } from 'svelte/store'
import { createSyncedStore, publish, onEvent, SYNC_EVENTS, SYNC_SELECTED_EVENTS } from './syncBus'
import type { TagEvent } from '../types'

export const events = createSyncedStore<TagEvent[]>([], SYNC_EVENTS)
export const selectedFilters = writable<Set<string>>(new Set())
export const detalleFilterVals = writable<Set<string>>(new Set())
export const showFavoritesOnly = writable(false)

export const selectedEventIds = (() => {
  const store = writable<Set<string>>(new Set())
  onEvent<{ value: string[] }>(SYNC_SELECTED_EVENTS, (data) => {
    store.set(new Set(data.value))
  })
  return {
    subscribe: store.subscribe,
    set(value: Set<string>) {
      store.set(value)
      publish(SYNC_SELECTED_EVENTS, { value: [...value] })
    },
    update(fn: (v: Set<string>) => Set<string>) {
      store.update((val) => {
        const next = fn(val)
        publish(SYNC_SELECTED_EVENTS, { value: [...next] })
        return next
      })
    },
  }
})()

export const filteredEvents = derived([events, selectedFilters, detalleFilterVals, showFavoritesOnly], ([$events, $selectedFilters, $detalleFilterVals, $showFavoritesOnly]) => {
  let list = $events
  if ($selectedFilters.size > 0) {
    list = list.filter(e => $selectedFilters.has(e.code))
  }
  if ($detalleFilterVals.size > 0) {
    list = list.filter(e => {
      if (!e.detalle_values) return false
      try {
        const vals = JSON.parse(e.detalle_values) as Record<string, string>
        return Object.entries(vals).some(([defId, val]) => $detalleFilterVals.has(`${defId}:${val}`))
      } catch { return false }
    })
  }
  if ($showFavoritesOnly) {
    list = list.filter(e => e.flagged)
  }
  return list
})

export function addEvent(event: TagEvent) {
  const current = get(events)
  const updated = [...current, event].sort((a, b) => a.start_time - b.start_time)
  events.set(updated)
}

export function removeEvent(id: string) {
  const current = get(events)
  const updated = current.filter(e => e.id !== id)
  events.set(updated)
}

export function toggleFilter(code: string) {
  selectedFilters.update(prev => {
    const next = new Set(prev)
    if (next.has(code)) next.delete(code)
    else next.add(code)
    return next
  })
}

export function toggleEventSelection(id: string) {
  selectedEventIds.update(prev => {
    const next = new Set(prev)
    if (next.has(id)) next.delete(id)
    else next.add(id)
    return next
  })
}
