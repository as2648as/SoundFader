/**
 * 產生 README 與使用說明的圖片：node tests/e2e/capture-readme.ts [只產生名稱開頭相同的]
 * 英文介面放 docs/images/，繁體中文介面放 docs/images/zh-TW/。內容是預覽的假資料，程式與裝置名稱改成一般的說法。
 * 分享預覽圖放 target/readme/，由擁有者在 GitHub 的設定上傳。
 */
import { chromium, type Page } from '@playwright/test'
import { copyFileSync, mkdirSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { buildPreview } from '../../scripts/build-preview.ts'
import type { StillLevels } from '../../ui/state/fake/core.ts'
import { edge } from './browser.ts'
import { PICTURES, social } from './readme/scenes.ts'
import { dress } from './readme/stage.ts'
import { LANGUAGES } from './readme/words.ts'
import { openPanel, PAGE } from './setup.ts'

/** 左右不同，每個輸出都有聲音，沒有過載。 */
const LEVELS: StillLevels = {
  f1: [-28, -28],
  f2: [-14, -18],
  f3: [-32, -26],
  f4: [-22, -27],
  dac: [-9, -12],
  f5: [-34, -34],
  f6: [-22, -28],
  f7: [-36, -31],
  f8: [-25, -30],
  win: [-20, -24],
  f9: [-12, -12],
  vmic: [-12, -12],
  f11: [-20, -23],
  f12: [-30, -27],
  f13: [-24, -28],
  phone: [-19, -22],
  w1: [-20, -23],
  w2: [-16, -19],
  ws: [-17, -20],
  w5: [-24, -27],
  ws2: [-28, -31],
}

/** 使用說明的四張圖要一樣大。 */
const TILE = { width: 980, height: 760 }

interface Shot {
  name: string
  size: { width: number; height: number }
  prepare: (page: Page, buttons: { edit: string; settings: string }) => Promise<unknown>
}

const SHOTS: Shot[] = [
  {
    name: 'overview',
    size: TILE,
    prepare: (page) => page.evaluate(() => window.useView('overview')),
  },
  { name: 'pads', size: TILE, prepare: (page) => page.locator('[data-pad=listen]').click() },
  {
    name: 'edit',
    size: TILE,
    prepare: async (page, { edit }) => {
      await page.getByRole('button', { name: edit, exact: true }).click()
      await page.locator('[data-channel=f2] .title').last().click()
    },
  },
  {
    name: 'appearance',
    size: TILE,
    prepare: async (page, { settings }) => {
      await page.getByRole('button', { name: settings, exact: true }).click()
      await page.locator('[data-page=appearance]').click()
      // 背景會透出來時才有「區塊深淺」
      await page.evaluate(() => window.panel.updateSettings({ background: { source: 'acrylic' } }))
    },
  },
]

const images = path.join(import.meta.dirname, '../../docs/images')
const [prefix = ''] = process.argv.slice(2)

await buildPreview()
const browser = await chromium.launch({ ...edge(), headless: true })
for (const words of LANGUAGES) {
  const { locale, folder, buttons } = words
  mkdirSync(path.join(images, folder), { recursive: true })
  for (const { name, size, prepare } of SHOTS.filter((shot) => shot.name.startsWith(prefix))) {
    const page = await browser.newPage({ ...PAGE, locale, viewport: size, deviceScaleFactor: 2 })
    await openPanel(page, LEVELS)
    await dress(page, words)
    await page.evaluate(() => window.panel.selectGroup('dac'))
    await prepare(page, buttons)
    await page.mouse.move(0, 0)
    await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
    await page.screenshot({ path: path.join(images, folder, `${name}.png`), animations: 'disabled', caret: 'hide' })
    await page.close()
  }
}

/** 動畫在首頁最先載入，太大會讓頁面變慢。 */
const MAX_BYTES = 5_000_000
for (const words of LANGUAGES) {
  for (const [name, draw] of Object.entries(PICTURES).filter(([name]) => name.startsWith(prefix))) {
    const file = await draw(browser, words)
    if (file.length > MAX_BYTES) throw new Error(`${name} 有 ${file.length} bytes，超過 ${MAX_BYTES}`)
    writeFileSync(path.join(images, words.folder, name), file)
    console.log(`${words.locale} ${name} ${Math.round(file.length / 1000)} KB`)
  }
}
if ('social-preview'.startsWith(prefix)) {
  const target = path.join(import.meta.dirname, '../../target/readme')
  mkdirSync(target, { recursive: true })
  writeFileSync(path.join(target, 'social-preview.png'), await social(browser, LANGUAGES[0]))
}
await browser.close()
copyFileSync(path.join(import.meta.dirname, '../../app/icons/icon.svg'), path.join(images, 'icon.svg'))
