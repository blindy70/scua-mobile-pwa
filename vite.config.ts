import { defineConfig } from 'vite'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import tailwindcss from '@tailwindcss/vite'

export default defineConfig({
  plugins: [svelte(), tailwindcss()],

  clearScreen: false,
  server: {
    port: 5199,
    strictPort: true,
    watch: {
      ignored: ['**/src-tauri/**'],
    },
  },
})
