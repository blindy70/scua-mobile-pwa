import { mount } from 'svelte'
import MobileApp from './MobileApp.svelte'
import '../app.css'
import './mobile.css'

const target = document.getElementById('app')
if (!target) throw new Error('No se encontró el elemento #app')

mount(MobileApp, { target })

if ('serviceWorker' in navigator) {
  window.addEventListener('load', () => {
    void navigator.serviceWorker.register('/sw-mobile.js').catch((e) => {
      console.warn('Service worker no disponible:', e)
    })
  })
}
