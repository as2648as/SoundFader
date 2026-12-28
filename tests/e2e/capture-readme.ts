/**
 * 產生 README 的截圖：node tests/e2e/capture-readme.ts [只產生名稱開頭相同的]
 * 英文介面放 docs/images/，繁體中文介面放 docs/images/zh-TW/。內容是預覽的假資料，裝置名稱改成一般的說法。
 */
import { chromium, type Page } from '@playwright/test'
import { copyFileSync, mkdirSync } from 'node:fs'
import path from 'node:path'
import { buildPreview } from '../../scripts/build-preview.ts'
import type { StillLevels } from '../../ui/state/fake/core.ts'
import { edge } from './browser.ts'
import { openPanel, PAGE } from './setup.ts'

const LANGUAGES = [
  {
    locale: 'en-US',
    folder: '',
    names: { dac: 'Speakers', win: 'Monitor', vmic: 'Virtual mic', phone: 'Phone', ws3: 'Virtual input' },
    mic: 'Mic',
    buttons: { edit: 'Edit layout', settings: 'Settings' },
  },
  {
    locale: 'zh-TW',
    folder: 'zh-TW',
    names: { dac: '喇叭', win: '螢幕', vmic: '虛擬麥克風', phone: '手機', ws3: '虛擬輸入' },
    mic: '麥克風',
    buttons: { edit: '編輯版面', settings: '設定' },
  },
]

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

/** 四張並排的圖要一樣大。 */
const TILE = { width: 980, height: 760 }

interface Shot {
  name: string
  size: { width: number; height: number }
  prepare: (page: Page, buttons: { edit: string; settings: string }) => Promise<unknown>
}

const SHOTS: Shot[] = [
  { name: 'main', size: { width: 1100, height: 680 }, prepare: async () => {} },
  {
    name: 'overview',
    size: TILE,
    prepare: (page) => page.evaluate(() => window.panel.updateSettings({ view: 'overview' })),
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
    },
  },
]

const images = path.join(import.meta.dirname, '../../docs/images')
const [prefix = ''] = process.argv.slice(2)

await buildPreview()
const browser = await chromium.launch({ ...edge(), headless: true })
for (const { locale, folder, names, mic, buttons } of LANGUAGES) {
  mkdirSync(path.join(images, folder), { recursive: true })
  for (const { name, size, prepare } of SHOTS.filter((shot) => shot.name.startsWith(prefix))) {
    const page = await browser.newPage({ ...PAGE, locale, viewport: size, deviceScaleFactor: 2 })
    await openPanel(page, LEVELS)
    await page.evaluate(
      async ({ names, mic }) => {
        window.fakeCore.setWindows(true)
        for (const [id, name] of Object.entries(names)) window.fakeCore.setDeviceName(id, name)
        for (const id of ['f1', 'f5', 'f9']) await window.fakeCore.request('fader.update', { id, name: mic })
        for (const [id, icon] of [['win', 'monitor'], ['vmic', 'microphone'], ['phone', 'cellphone']]) window.fakeCore.setIcon(id, icon)
        window.panel.selectGroup('dac')
      },
      { names, mic },
    )
    await prepare(page, buttons)
    await page.mouse.move(0, 0)
    await page.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
    await page.screenshot({ path: path.join(images, folder, `${name}.png`), animations: 'disabled', caret: 'hide' })
    await page.close()
  }
}
await browser.close()
copyFileSync(path.join(import.meta.dirname, '../../app/icons/icon.svg'), path.join(images, 'icon.svg'))
