import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'
import manifest from './package.json' with { type: 'json' }

export default defineConfig({
  root: 'ui',
  plugins: [svelte({ configFile: false })],
  define: { __APP_VERSION__: JSON.stringify(manifest.version) },
  clearScreen: false,
  // Tauri 以固定網址載入開發中的介面，見 app/tauri.conf.json 的 devUrl
  server: { port: 1420, strictPort: true },
  build: { outDir: '../dist', emptyOutDir: true, target: 'es2023' },
  test: {
    root: import.meta.dirname,
    include: ['ui/**/*.test.ts', 'scripts/**/*.test.ts'],
  },
})
