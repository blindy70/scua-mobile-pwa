import { writable, derived, get, type Writable } from 'svelte/store'
import { createSyncedStore, publish, onEvent, SYNC_EVENTS, SYNC_SELECTED_EVENTS, SYNC_SELECTED_FILTERS, SYNC_DETAIL_FILTERS, SYNC_FAVORITES_ONLY } from './syncBus'
import type { TagEvent } from '../types'

export const events = createSyncedStore<TagEvent[]>([], SYNC_EVENTS)

function createSyncedSetStore(initial: Set<string>, event: string): Writable<Set<string>> {
  const store = writable<Set<string>>(initial)
  onEvent<{ value: string[] }>(event, (data) => {
    store.set(new Set(data.value))
  })
  return {
    subscribe: store.subscribe,
    set(value: Set<string>) {
      store.set(value)
      publish(event, { value: [...value] })
    },
    update(fn: (v: Set<string>) => Set<string>) {
      store.update((val) => {
        const next = fn(val)
        publish(event, { value: [...next] })
        return next
      })
    },
  }
}

export const selectedFilters = createSyncedSetStore(new Set<string>(), SYNC_SELECTED_FILTERS)
export const detalleFilterVals = createSyncedSetStore(new Set<string>(), SYNC_DETAIL_FILTERS)
export const showFavoritesOnly = createSyncedStore<boolean>(false, SYNC_FAVORITES_ONLY)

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
    const byDef = new Map<string, Set<string>>()
    for (const key of $detalleFilterVals) {
      const sep = key.indexOf(':')
      if (sep < 0) continue
      const defId = key.slice(0, sep)
      const val = key.slice(sep + 1)
      let set = byDef.get(defId)
      if (!set) { set = new Set(); byDef.set(defId, set) }
      set.add(val)
    }
    list = list.filter(e => {
      if (!e.detalle_values) return false
      let vals: Record<string, string>
      try {
        vals = JSON.parse(e.detalle_values) as Record<string, string>
      } catch { return false }
      for (const [defId, wanted] of byDef) {
        if (!Object.prototype.hasOwnProperty.call(vals, defId)) return false
        if (!wanted.has(vals[defId])) return false
      }
      return true
    })
  }
  if ($showFavoritesOnly) {
    list = list.filter(e => e.flagged)
  }
  return list
})

export function clearEventFilters() {
  selectedFilters.set(new Set())
  detalleFilterVals.set(new Set())
  showFavoritesOnly.set(false)
}

export function pruneDetalleFilterVals(validValues: Map<string, Set<string>>) {
  const prev = get(detalleFilterVals)
  const next = new Set<string>()
  for (const key of prev) {
    const sep = key.indexOf(':')
    if (sep < 0) continue
    const opts = validValues.get(key.slice(0, sep))
    if (opts && opts.has(key.slice(sep + 1))) next.add(key)
  }
  if (next.size === prev.size) return
  detalleFilterVals.set(next)
}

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
