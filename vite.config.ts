import path from 'node:path'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { defineConfig } from 'vitest/config'
import { basicModules } from './scripts/basic-modules.ts'
import { readVersion } from './scripts/version.ts'

export default defineConfig({
  root: 'ui',
  plugins: [svelte({ configFile: false }), basicModules()],
  define: { __APP_VERSION__: JSON.stringify(readVersion()) },
  clearScreen: false,
  // Tauri 以固定網址載入開發中的介面，見 app/tauri.conf.json 的 devUrl
  server: { port: 1420, strictPort: true },
  build: {
    outDir: '../dist',
    emptyOutDir: true,
    target: 'es2023',
    // 主視窗與系統匣的小面板
    rolldownOptions: { input: ['ui/index.html', 'ui/flyout.html'].map((page) => path.join(import.meta.dirname, page)) },
  },
  test: {
    root: import.meta.dirname,
    include: ['ui/**/*.test.ts', 'plugins/**/*.test.ts', 'scripts/**/*.test.ts'],
  },
})
