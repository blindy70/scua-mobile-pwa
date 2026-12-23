const CACHE = 'scua-mobile-v7'
const SHELL = ['/mobile.html', '/manifest-mobile.webmanifest', '/favicon.png', '/scua-icon-192.png', '/scua-icon-512.png', '/apple-touch-icon.png']

self.addEventListener('install', (event) => {
  event.waitUntil(caches.open(CACHE).then((cache) => cache.addAll(SHELL)).then(() => self.skipWaiting()))
})

self.addEventListener('activate', (event) => {
  event.waitUntil(
    caches.keys().then((keys) => Promise.all(keys.filter((k) => k !== CACHE).map((k) => caches.delete(k)))).then(() => self.clients.claim()),
  )
})

self.addEventListener('fetch', (event) => {
  const req = event.request
  if (req.method !== 'GET') return
  const url = new URL(req.url)
  if (url.origin !== self.location.origin) return
  const isMobile =
    url.pathname === '/mobile.html' ||
    url.pathname === '/manifest-mobile.webmanifest' ||
    url.pathname === '/favicon.png' ||
    url.pathname === '/scua-icon-192.png' ||
    url.pathname === '/scua-icon-512.png' ||
    url.pathname === '/apple-touch-icon.png' ||
    url.pathname === '/sw-mobile.js' ||
    url.pathname.startsWith('/src/mobile/') ||
    url.pathname.startsWith('/assets/')
  if (!isMobile) return
  event.respondWith(
    caches.match(req).then((hit) => {
      if (hit) return hit
      return fetch(req)
        .then((res) => {
          if (!res.ok) return res
          const copy = res.clone()
          caches.open(CACHE).then((cache) => cache.put(req, copy))
          return res
        })
        .catch(() => caches.match('/mobile.html'))
    }),
  )
})
