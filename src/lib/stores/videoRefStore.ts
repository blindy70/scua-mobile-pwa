import { writable } from 'svelte/store'

export const videoElement = writable<HTMLVideoElement | null>(null)
