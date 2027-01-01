/** README 每張圖的內容：主視覺的動畫與靜態版、小面板的動畫、六個亮點，以及分享預覽圖。 */
import type { Browser } from '@playwright/test'
import { readFileSync } from 'node:fs'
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

/** 逐格拍舞台，時間只在每一格之間前進。 */
class Film {
  readonly #stage: Stage
  readonly #encoder: Encoder
  #frames = 0

  private constructor(stage: Stage, encoder: Encoder) {
    this.#stage = stage
    this.#encoder = encoder
  }

  static start = async (browser: Browser, stage: Stage, { width, height }: Size, scale: number) =>
    new Film(stage, await Encoder.open(browser, { width: width * scale, height: height * scale }, 0.88))

  /** 已經拍了幾秒。 */
  get seconds() {
    return this.#frames / FPS
  }

  async #shoot() {
    const at = (count: number) => Math.round((count * 1000) / FPS)
    await this.#encoder.add(await this.#stage.page.screenshot({ caret: 'hide' }), at(this.#frames + 1) - at(this.#frames))
    this.#frames++
    await this.#stage.pass(1 / FPS)
  }

  hold = async (seconds: number) => {
    for (let count = Math.round(seconds * FPS); count > 0; count--) await this.#shoot()
  }

  /** 移動滑鼠，兩端慢、中間快。 */
  go = async (to: { x: number; y: number }, seconds: number) => {
    const from = this.#stage.at
    const steps = Math.round(seconds * FPS)
    for (let step = 1; step <= steps; step++) {
      const eased = (1 - Math.cos((Math.PI * step) / steps)) / 2
      await this.#stage.point(from.x + (to.x - from.x) * eased, from.y + (to.y - from.y) * eased)
      await this.#shoot()
    }
  }

  click = async (seconds: number) => {
    await this.#stage.page.mouse.down()
    await this.#stage.page.mouse.up()
    await this.hold(seconds)
  }

  finish = () => this.#encoder.finish()
}

/** 約 10 秒：調音量、換輸出、切換排法、換樣式與背景、按按鈕，最後回到第一格。 */
const motion: Draw = async (browser, words) => {
  const scale = 1.75
  const stage = await Stage.open(browser, words, HERO, HERO_WINDOW, scale)
  await stage.furnish(words, { matrix: false })
  const { page, panel } = stage
  const film = await Film.start(browser, stage, HERO, scale)
  const { hold, go, click } = film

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
  const rest = LOOP - film.seconds
  await click(rest)
  return film.finish()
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

// ---- 小面板的動畫 ----

/** 只取螢幕的右下角，縮到 400 px 寬時仍看得清楚。 */
const CORNER: Size = { width: 480, height: 420 }
const CLIP_SCALE = 2
const TASKBAR = 48
/** 和正式程式相同，離工作區的邊緣 4 px。 */
const MARGIN = 4
/** 圖示的中心。 */
const ICON = { x: 262, y: CORNER.height - TASKBAR / 2 }
/** 桌面上的空位，動畫從這裡開始，也在這裡結束。 */
const REST = { x: 36, y: 290 }

const line = (path: string) =>
  `<svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="#fff" stroke-width="1.3" stroke-linecap="round" stroke-linejoin="round"><path d="${path}"/></svg>`

/** 示意的工作列與圖示的提示，不是介面的一部分。 */
const taskbar = ({ tray }: Words) => `
  <style>
    .caption { top: 16px; bottom: auto; }
    .taskbar {
      position: fixed; inset: auto 0 0; height: ${TASKBAR}px; display: flex; align-items: center; justify-content: flex-end; gap: 12px; padding-right: 14px;
      background: rgb(28 28 38 / .82); backdrop-filter: blur(30px) saturate(1.4); border-top: 1px solid rgb(255 255 255 / .1);
      small { text-align: right; font-size: 12px; line-height: 16px; white-space: pre; }
    }
    .tray { position: fixed; left: ${ICON.x - 16}px; top: ${ICON.y - 16}px; width: 32px; height: 32px; padding: 7px; border-radius: 5px; svg { display: block; width: 18px; height: 18px; } }
    .tray.over { background: rgb(255 255 255 / .12); }
    .tip {
      position: fixed; left: ${ICON.x}px; bottom: ${TASKBAR + 8}px; z-index: 8; visibility: hidden; transform: translateX(-50%); padding: 6px 10px 7px;
      border: 1px solid rgb(255 255 255 / .14); border-radius: 5px; background: #2c2c2c; box-shadow: 0 6px 16px rgb(0 0 0 / .35); font-size: 15px; line-height: 21px; white-space: pre;
    }
  </style>
  <div class="taskbar">
    ${line('M2 6.2a8.6 8.6 0 0 1 12 0M4.2 8.8a5.4 5.4 0 0 1 7.6 0M6.4 11.3a2.3 2.3 0 0 1 3.2 0M8 13v.01')}
    ${line('M2.5 6.2h2.3L8 3.4v9.2L4.8 9.8H2.5zM10.4 6a2.8 2.8 0 0 1 0 4M12.4 4.2a5.4 5.4 0 0 1 0 7.6')}
    ${line('M1.5 5.5h11v5.5h-11zM14.5 7.3v2M3.5 7.4v1.7M5.5 7.4v1.7M7.5 7.4v1.7')}
    <small>${tray.time}\n${tray.date}</small>
  </div>
  <div class="tray">${readFileSync(path.join(import.meta.dirname, '../../../app/icons/icon.svg'), 'utf8')}</div>
  <div class="tip"></div>`

async function openCorner(browser: Browser, words: Words): Promise<Stage> {
  const place = { x: CORNER.width - MARGIN - 400, y: CORNER.height - TASKBAR - MARGIN - 620, width: 400, height: 620 }
  const stage = await Stage.open(browser, words, CORNER, place, CLIP_SCALE, taskbar(words), undefined, FLYOUT_URL)
  await stage.furnish(words, { matrix: false })
  await stage.panel.evaluate(async () => {
    // 只留主要輸出，上面才放得下字幕
    window.fakeCore.setPlaying(['w4', 'w5', 'w8'], false)
    await window.fakeCore.request('fader.set', { id: 'ws', db: -6 })
  })
  await stage.pass(1)
  await stage.shrinkDown('[data-flyout]')
  return stage
}

/** 指著圖示時的提示，內容與格式和 app/src/tray.rs 的 `tip` 相同。 */
async function setTip(stage: Stage, visible: boolean) {
  const text = await stage.panel.evaluate(() => {
    const { groups, faders, flyout } = window.panel.snapshot
    const group = groups[flyout.main!.group]
    const db = Object.values(faders).find((one) => one.master && one.group === group.id)!.db as number
    return `SoundFader\n${window.panel.nameOfGroup(group)} · ${db > 0 ? '+' : ''}${db.toFixed(1)} dB`
  })
  await stage.page.evaluate(
    ([text, visibility]) => {
      const tip = document.querySelector<HTMLElement>('.tip')!
      tip.textContent = text
      tip.style.visibility = visibility
    },
    [text, visible ? 'visible' : 'hidden'],
  )
}

const overIcon = (stage: Stage, on: boolean) => stage.page.evaluate((on) => document.querySelector('.tray')!.classList.toggle('over', on), on)

/** 約 9 秒：打開小面板、調一個程式、點外面收起、在圖示上滾動，滑鼠回到原位後接回第一格。 */
const clip: Draw = async (browser, words) => {
  const { tray } = words
  const stage = await openCorner(browser, words)
  const { page, panel } = stage
  const film = await Film.start(browser, stage, CORNER, CLIP_SCALE)
  const { hold, go, click } = film
  const toIcon = async (seconds: number) => {
    await go(ICON, seconds)
    await overIcon(stage, true)
  }

  await stage.show(false)
  await stage.point(REST.x, REST.y)
  await stage.caption(tray.open)
  await hold(0.5)
  await toIcon(0.7)
  await hold(0.15)
  await stage.show(true)
  await hold(0.9)

  await stage.caption(tray.level)
  await overIcon(stage, false)
  const cap = await stage.middleOf('[data-channel=w1] .cap')
  await go(cap, 0.6)
  await page.mouse.down()
  await go({ x: cap.x - 56, y: cap.y }, 0.7)
  await go({ x: cap.x - 14, y: cap.y }, 0.5)
  await page.mouse.up()
  await hold(0.3)

  await stage.caption(tray.close)
  await go({ x: REST.x, y: cap.y }, 0.6)
  await click(0.2)
  await stage.show(false)
  await hold(0.5)

  await stage.caption(tray.wheel)
  await toIcon(0.6)
  await hold(0.3)
  await setTip(stage, true)
  await hold(0.5)
  for (const notch of [-1, -1, -1, -1, 1, 1, 1, 1]) {
    // 每格是設定的「滾輪與方向鍵每次調整」，和 app/src/tray_link.rs 相同
    await panel.evaluate((notch) => {
      const db = window.panel.snapshot.faders.ws.db as number
      return window.fakeCore.request('fader.set', { id: 'ws', db: db + notch * window.panel.settings.step })
    }, notch)
    await setTip(stage, true)
    await hold(0.2)
  }
  await hold(0.4)
  await setTip(stage, false)
  await overIcon(stage, false)
  await stage.caption(tray.open)
  await go(REST, 0.6)
  return film.finish()
}

const clipStill: Draw = async (browser, words) => {
  const stage = await openCorner(browser, words)
  await overIcon(stage, true)
  await stage.point(ICON.x, ICON.y)
  await stage.caption(words.tray.open)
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
  'flyout-clip.webp': clip,
  'flyout-clip-still.webp': clipStill,
}
