/** README 每張圖的內容：主視覺的動畫與靜態版、六個亮點，以及分享預覽圖。 */
import type { Browser } from '@playwright/test'
import path from 'node:path'
import { buildStyles } from '../../../scripts/build-plugin.ts'
import { LOOP, socialText, Stage, type Box, type Size, type Words } from './stage.ts'
import { FLYOUT_URL } from '../setup.ts'
import { Encoder, toWebp } from './webp.ts'

type Draw = (browser: Browser, words: Words) => Promise<Buffer>

const HEADPHONES = '[data-output=ws2]'
const title = (id: string) => `[data-channel="${id}"] [data-title]`
const pad = (index: number) => `[data-pad] >> nth=${index}`

/** 每支推桿各用一種內建樣式。 */
const MIXED = { w2: 'inside', w1: 'knob', w3: 'meter', w4: 'beside' }
const mixStyles = (stage: Stage) =>
  stage.panel.evaluate(async (styles) => {
    for (const [id, style] of Object.entries(styles)) await window.fakeCore.request('fader.update', { id, style: `soundfader.styles/${style}` })
  }, MIXED)

// ---- 主視覺 ----

const FPS = 20
const HERO: Size = { width: 960, height: 620 }
const HERO_WINDOW: Box = { x: 40, y: 26, width: 880, height: 532 }

/** 約 10 秒：調音量、換輸出、切換排法、換樣式與背景、按按鈕，最後回到第一格。 */
const motion: Draw = async (browser, words) => {
  const scale = 1.75
  const stage = await Stage.open(browser, words, HERO, HERO_WINDOW, scale)
  await stage.furnish(words, { matrix: false })
  const { page, panel } = stage
  const encoder = await Encoder.open(browser, { width: HERO.width * scale, height: HERO.height * scale }, 0.88)
  let frames = 0

  const shoot = async () => {
    const at = (count: number) => Math.round((count * 1000) / FPS)
    await encoder.add(await page.screenshot({ caret: 'hide' }), at(frames + 1) - at(frames))
    frames++
    await stage.pass(1 / FPS)
  }
  const hold = async (seconds: number) => {
    for (let count = Math.round(seconds * FPS); count > 0; count--) await shoot()
  }
  /** 移動滑鼠，兩端慢、中間快。 */
  const go = async (to: { x: number; y: number }, seconds: number) => {
    const from = stage.at
    const steps = Math.round(seconds * FPS)
    for (let step = 1; step <= steps; step++) {
      const eased = (1 - Math.cos((Math.PI * step) / steps)) / 2
      await stage.point(from.x + (to.x - from.x) * eased, from.y + (to.y - from.y) * eased)
      await shoot()
    }
  }
  const click = async (seconds: number) => {
    await page.mouse.down()
    await page.mouse.up()
    await hold(seconds)
  }

  await panel.evaluate(() => window.panel.updateSettings({ layoutOptions: { 'soundfader.layouts/flow': { direction: 'horizontal' } } }))
  const cap = await stage.middleOf('[data-channel=w1] .cap')
  await stage.point(cap.x, cap.y)
  await stage.caption(words.captions.level)
  await stage.pass(0.2)
  await hold(0.5)
  await page.mouse.down()
  await go({ x: cap.x, y: cap.y + 62 }, 0.6)
  await go({ x: cap.x, y: cap.y + 18 }, 0.5)
  await page.mouse.up()

  await stage.caption(words.captions.move)
  await go(await stage.middleOf(title('w2')), 0.4)
  await page.mouse.down()
  await go(await stage.middleOf(HEADPHONES), 0.8)
  await hold(0.2)
  await page.mouse.up()
  await hold(1)
  await click(0.7)

  await stage.caption(words.captions.layout)
  await go(await stage.middleOf('[data-layout$="/flow"]'), 0.5)
  await click(0.9)

  await stage.caption(words.captions.look)
  await panel.evaluate(() => {
    window.useView('single', 'vertical')
    window.panel.selectGroup('ws')
  })
  await hold(0.3)
  for (const style of ['meter', 'knob']) {
    await panel.evaluate((to) => window.useStyle(to), style)
    await hold(0.5)
  }
  await panel.evaluate(async () => {
    window.fakeScenery.image = async ({ dim }) => {
      const canvas = new OffscreenCanvas(480, 300)
      const paint = canvas.getContext('2d')!
      const fill = paint.createLinearGradient(0, 0, 480, 300)
      for (const [at, color] of [[0, '#0f8f9c'], [0.45, '#2456c9'], [1, '#7c2fd0']] as const) fill.addColorStop(at, color)
      paint.fillStyle = fill
      paint.fillRect(0, 0, 480, 300)
      paint.fillStyle = `rgb(13 16 23 / ${dim / 100})`
      paint.fillRect(0, 0, 480, 300)
      return paint.getImageData(0, 0, 480, 300)
    }
    window.fakeCore.chosenImage = 'aurora.png'
    await window.fakeCore.request('image.choose', {})
    window.panel.updateSettings({ background: { source: 'image', image: { dim: 15 } }, accent: '#58a6ff' })
  })
  await hold(0.6)

  await stage.caption(words.captions.press)
  await go(await stage.middleOf(pad(0)), 0.5)
  const rest = LOOP - frames / FPS
  await click(rest)
  return encoder.finish()
}

/** 一張看得到透明背景、程式圖示與不同樣式。 */
const still: Draw = async (browser, words) => {
  const stage = await Stage.open(browser, words, { width: 1120, height: 680 }, { x: 60, y: 40, width: 1000, height: 600 }, 2)
  await stage.furnish(words, { matrix: false })
  await mixStyles(stage)
  await stage.pass(2)
  return shootStill(browser, stage)
}

async function shootStill(browser: Browser, stage: Stage): Promise<Buffer> {
  await stage.panel.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  const png = await stage.page.screenshot({ caret: 'hide' })
  await stage.page.close()
  return toWebp(browser, png, 0.88)
}

// ---- 六個亮點 ----

/** 兩欄並排時一欄約 400 px 寬，圖裡的文字要和介面上差不多大。 */
const TILE: Size = { width: 440, height: 290 }

/** 視窗比圖大，只露出重點的部分。 */
const highlight =
  (window: Box, matrix: boolean, play: (stage: Stage, words: Words) => Promise<unknown>, prepare?: Parameters<typeof Stage.open>[6]): Draw =>
  async (browser, words) => {
    const stage = await Stage.open(browser, words, TILE, window, 2.5, '', prepare)
    await stage.furnish(words, { matrix })
    await play(stage, words)
    return shootStill(browser, stage)
  }

const apps = highlight({ x: 16, y: 16, width: 690, height: 440 }, false, async (stage) => {
  const from = await stage.middleOf(title('w2'))
  const to = await stage.middleOf(HEADPHONES)
  await stage.point(from.x, from.y)
  await stage.page.mouse.down()
  await stage.point(from.x - 20, from.y)
  await stage.point(to.x + 16, to.y + 4)
  await stage.pass(0.5)
})

const buttons = highlight({ x: -376, y: -196, width: 800, height: 470 }, false, async (stage) => {
  // 在圖的外面，滑鼠按不到
  await stage.panel.locator(pad(0)).evaluate((button) => window.fakeCore.request('pad.press', { id: (button as HTMLElement).dataset.pad! }))
  const { x, y } = await stage.middleOf(pad(3))
  await stage.point(x, y)
  await stage.page.mouse.down()
  await stage.page.mouse.up()
  await stage.pass(0.5)
})

const ai = highlight({ x: -216, y: -186, width: 640, height: 460 }, false, async (stage, words) => {
  await stage.panel.evaluate((words) => {
    window.fakeCore.addMessage({
      kind: 'change.proposal',
      level: 'info',
      title: { key: 'change.proposal', args: { client: { key: 'client.ai' } } },
      items: [
        {
          title: { key: 'change.pad.add', args: { pad: words.pads.movie } },
          body: [
            { key: 'action.mute.on', args: { target: words.apps.w3 } },
            { key: 'action.volume', args: { target: words.apps.w2, db: -20 } },
          ],
          target: null,
        },
      ],
      buttons: [
        { id: 'reject', label: { key: 'button.reject' }, primary: false },
        { id: 'accept', label: { key: 'button.accept' }, primary: true },
      ],
      attention: true,
    })
  }, words)
  await stage.pass(1)
})

const looks = highlight({ x: -196, y: -74, width: 652, height: 470 }, false, async (stage) => {
  await mixStyles(stage)
  await stage.pass(2)
})

/** 範例插件的樣式，原始碼在 plugins/demo。 */
const plugins = highlight(
  { x: -196, y: -74, width: 652, height: 470 },
  false,
  async (stage) => {
    await stage.panel.evaluate(async () => {
      Object.assign(window.fakeCore, { chosenPlugin: 'Demo', chosenAbilities: ['styles'] })
      await window.fakeCore.request('plugin.add', {})
      await window.fakeCore.request('plugin.enable', { id: 'external' })
      window.panel.updateSettings({ style: 'external/blocks' })
    })
    await stage.pass(2)
  },
  async (page) => {
    const code = await buildStyles(path.join(import.meta.dirname, '../../../plugins/demo'), 'styles.js')
    await page.addInitScript((text) => {
      const url = URL.createObjectURL(new Blob([text], { type: 'text/javascript' }))
      // 只有面板允許載入，外面的舞台沒有用到
      void import(/* @vite-ignore */ url).then((module) => (window.externalStyles = module.default))
    }, code)
  },
)

const matrix = highlight({ x: 16, y: 16, width: 690, height: 440 }, true, async (stage) => {
  await stage.panel.evaluate(() => window.panel.selectGroup('dac'))
  await stage.pass(1)
})

// ---- 使用說明 ----

/** 系統匣的小面板，視窗的大小和正式程式相同。 */
const flyout: Draw = async (browser, words) => {
  const stage = await Stage.open(browser, words, { width: 440, height: 660 }, { x: 20, y: 20, width: 400, height: 620 }, 2, '', undefined, FLYOUT_URL)
  await stage.furnish(words, { matrix: false })
  // 只留兩個輸出，圖才不會太長
  await stage.panel.evaluate(() => window.fakeCore.setPlaying(['w4', 'w5'], false))
  await stage.pass(1)
  await stage.shrinkTo('[data-flyout]')
  return shootStill(browser, stage)
}

// ---- 分享預覽圖 ----

/** 貼連結時顯示的圖，由擁有者在 GitHub 的設定上傳，不放在 repo。 */
export const social = async (browser: Browser, words: Words): Promise<Buffer> => {
  const stage = await Stage.open(browser, words, { width: 1280, height: 640 }, { x: 490, y: 60, width: 900, height: 520 }, 1, socialText(words.tagline))
  await stage.furnish(words, { matrix: false })
  await mixStyles(stage)
  await stage.pass(2)
  const png = await stage.page.screenshot({ caret: 'hide' })
  await stage.page.close()
  return png
}

export const PICTURES: Record<string, Draw> = {
  'hero.webp': motion,
  'hero-still.webp': still,
  'apps.webp': apps,
  'buttons.webp': buttons,
  'ai.webp': ai,
  'looks.webp': looks,
  'plugins.webp': plugins,
  'matrix.webp': matrix,
  'flyout.webp': flyout,
}
