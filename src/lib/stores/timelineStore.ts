import { writable } from 'svelte/store'

export const timelineZoom = writable(1)

export function zoomForProject(projectId: string): number {
  try {
    const v = parseFloat(localStorage.getItem(`scua:lastzoom:${projectId}`) ?? '')
    if (isFinite(v) && v >= 1 && v <= 20) return v
  } catch {}
  return 1
}

export function saveZoomForProject(projectId: string, zoom: number) {
  try {
    localStorage.setItem(`scua:lastzoom:${projectId}`, String(zoom))
  } catch {}
}