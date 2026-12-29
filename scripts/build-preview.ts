// 把介面預覽建置成單一 HTML 檔，可以直接用瀏覽器開啟，不需要伺服器。介面測試也使用這個檔案。
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { build, type Rolldown } from 'vite'
import { basicModules } from './basic-modules.ts'
import { readVersion } from './version.ts'

const root = path.dirname(import.meta.dirname)

export const PREVIEW_FILE = path.join(root, 'target/preview/soundfader-preview.html')

/** 檢查樣式插件用的頁面。 */
export const STYLE_CHECK_FILE = path.join(root, 'target/preview/style-check.html')

/**
 * 樣式規則和 app/tauri.conf.json 相同：寫在 HTML 裡的 style 屬性與執行時加入的 <style> 不會生效。
 * 程式與樣式內嵌在檔案裡，所以改用 nonce 放行；要檢查的插件由頁面自己建立網址載入。
 */
const POLICY = "default-src 'none'; script-src 'nonce-preview' blob:; style-src 'nonce-preview'; img-src data:"

/** 把一個頁面和它用到的程式、樣式放進同一個檔案。 */
async function buildPage(source: string, title: string, target: string) {
  const result = (await build({
    configFile: false,
    root: path.join(root, 'ui'),
    logLevel: 'warn',
    plugins: [svelte({ configFile: false }), basicModules()],
    define: { __APP_VERSION__: JSON.stringify(readVersion()) },
    build: {
      write: false,
      target: 'es2023',
      modulePreload: false,
      rolldownOptions: { input: path.join(root, 'ui', source) },
    },
  })) as Rolldown.RolldownOutput

  const styles: string[] = []
  const scripts: string[] = []
  for (const file of result.output) {
    if (file.type === 'chunk') scripts.push(file.code)
    else if (file.fileName.endsWith('.css')) styles.push(String(file.source))
  }
  if (scripts.length !== 1) throw new Error(`${title}應該只有一個程式檔，實際有 ${scripts.length} 個`)

  const html = `<!doctype html>
<html lang="zh-Hant">
  <head>
    <meta charset="UTF-8" />
    <meta http-equiv="Content-Security-Policy" content="${POLICY}" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <meta name="color-scheme" content="dark" />
    <title>${title}</title>
    <style nonce="preview">${styles.join('\n')}</style>
  </head>
  <body>
    <div id="app"></div>
    <script type="module" nonce="preview">${scripts[0].replaceAll('</script', '<\\/script')}</script>
  </body>
</html>
`
  mkdirSync(path.dirname(target), { recursive: true })
  writeFileSync(target, html)
  return target
}

export const buildPreview = () => buildPage('preview.html', 'SoundFader 介面預覽', PREVIEW_FILE)
export const buildStyleCheck = () => buildPage('style-check.html', 'SoundFader 樣式檢查', STYLE_CHECK_FILE)

if (import.meta.main) console.log(await buildPreview())
