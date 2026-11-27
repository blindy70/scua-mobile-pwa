import { get } from 'svelte/store'
import { currentTime, isPlaying } from './videoStore'
import { isLive } from './liveStore'

// El tiempo de vídeo se sincroniza entre ventanas con eventos `timeupdate`
// (~4 Hz), por lo que leer directamente el store al etiquetar puede desplazar
// la marca hasta 250 ms respecto al instante real de la pulsación. Guardamos
// una ancla (tiempo de vídeo + instante de reloj local) y extrapolamos mientras
// la reproducción avanza para obtener el tiempo exacto en el momento del clic.

const MAX_ANCHOR_AGE_MS = 500

let anchorTime = 0
let anchorWallMs = 0

currentTime.subscribe((t) => {
  anchorTime = t
  anchorWallMs = Date.now()
})

function storedPlaybackRate(): number {
  try {
    const v = parseFloat(localStorage.getItem('scua:playback-rate') ?? '')
    return Number.isFinite(v) && v > 0 ? v : 1
  } catch {
    return 1
  }
}

/** Tiempo de vídeo estimado en el instante actual, en segundos. */
export function getMediaTime(): number {
  const ageMs = Date.now() - anchorWallMs
  if (!get(isPlaying) || ageMs < 0 || ageMs > MAX_ANCHOR_AGE_MS) return anchorTime
  const rate = get(isLive) ? 1 : storedPlaybackRate()
  return anchorTime + (ageMs / 1000) * rate
}
