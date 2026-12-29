import { existsSync, readFileSync } from 'node:fs'
import path from 'node:path'
import { pathToFileURL } from 'node:url'
import { expect, test } from 'vitest'
import { readLayouts } from '../ui/layout-plugins/read.ts'
import { buildPlugin, targetDir } from './build-plugin.ts'
import { importModule } from './import-module.ts'
import { readVersion } from './version.ts'

test('建置內建排法_打包成一個模組，四種語言都有名稱', async () => {
  const folder = await buildPlugin('layouts', { folder: path.join(targetDir, 'tmp/build-plugin') })
  const manifest = JSON.parse(readFileSync(path.join(folder, 'plugin.json'), 'utf8'))
  expect(manifest).toMatchObject({ id: 'soundfader.layouts', version: readVersion(), layouts: 'layouts.js' })
  expect(manifest).not.toHaveProperty('run')
  // 模組裡不能再匯入別的檔案，主程式不會提供
  const file = path.join(folder, manifest.layouts)
  expect(readFileSync(file, 'utf8')).not.toMatch(/\b(?:from\s*|import\s*\(?\s*)["']/)
  const layouts = readLayouts(manifest.id, await importModule(pathToFileURL(file).href))
  expect(layouts.map(({ id }) => id)).toEqual(['single', 'pack', 'fill', 'side', 'rail', 'grid'].map((id) => `soundfader.layouts/${id}`))
  for (const locale of ['en', 'zh-TW', 'zh-CN', 'ja'] as const) {
    const text = path.join(folder, 'locales', `${locale}.json`)
    expect(existsSync(text) && JSON.parse(readFileSync(text, 'utf8')).name, locale).toBeTruthy()
    for (const { id, name } of layouts) expect(name[locale], `${id} ${locale}`).toBeTruthy()
  }
})

test('建置內建樣式_打包成一個模組，樣式表放在模組裡，每次載入都有自己的一份', async () => {
  const folder = await buildPlugin('styles', { folder: path.join(targetDir, 'tmp/build-plugin') })
  const manifest = JSON.parse(readFileSync(path.join(folder, 'plugin.json'), 'utf8'))
  expect(manifest).toMatchObject({ id: 'soundfader.styles', version: readVersion(), styles: 'styles.js' })
  const script = readFileSync(path.join(folder, manifest.styles), 'utf8')
  expect(script).not.toMatch(/\b(?:from\s*|import\s*\(?\s*)["']/)
  // 正式版的安全規則不允許插入 <style>
  expect(script).not.toContain("createElement('style')")
  expect(script).toContain('adoptedStyleSheets')
  expect(script).not.toContain('__SOUNDFADER_CSS__')
})
