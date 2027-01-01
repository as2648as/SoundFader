/**
 * README 圖片的舞台：自己畫的桌布上放一個 SoundFader 視窗，裡面是真的介面與假資料。
 * 壓克力在正式程式由 Windows 模糊視窗後面的內容，這裡用 CSS 做相同的事；壓暗與各區的深淺都是介面自己畫的。
 */
import type { Browser, Frame, Page } from '@playwright/test'
import { writeFileSync } from 'node:fs'
import path from 'node:path'
import { PREVIEW_FILE } from '../../../scripts/build-preview.ts'
import { ICONS, type IconName } from '../../../ui/components/base/icons.ts'
import type { StillLevels } from '../../../ui/state/fake/core.ts'
import { NOW, PAGE, PANEL_URL, preparePanel } from '../setup.ts'

export interface Size {
  width: number
  height: number
}

export interface Box extends Size {
  x: number
  y: number
}

export interface Words {
  locale: string
  folder: string
  apps: Record<AppId, string>
  outputs: Record<'ws' | 'ws2' | 'ws3' | 'dac' | 'win' | 'vmic' | 'phone', string>
  sources: Record<'mic' | 'sys' | 'chat' | 'web', string>
  pads: Record<'meeting' | 'night' | 'mute' | 'listen' | 'movie', string>
  modes: [everyday: string, meeting: string, night: string]
  captions: Record<'level' | 'move' | 'layout' | 'look' | 'press', string>
  /** 小面板的動畫，以及工作列右邊的時鐘。 */
  tray: Record<'open' | 'level' | 'close' | 'wheel' | 'time' | 'date', string>
  tagline: [string, string]
  buttons: { edit: string; settings: string }
}

/**
 * 一般的名稱與自己配色的圖示。真實軟體的商標放在宣傳圖裡，會讓人以為和那些軟體有合作。
 * 鍵是假資料裡的推桿，`tile` 是它的圖示代號。
 */
const APPS = {
  w2: { tile: 'Spotify', icon: 'music', from: '#ff5f9e', to: '#c2347f', color: '#ff7ab2' },
  w1: { tile: 'Chrome', icon: 'web', from: '#4cb8ff', to: '#2774d8', color: '#58b4ff' },
  w3: { tile: 'Steam', icon: 'gamepad-variant', from: '#ffb152', to: '#e0702a', color: '#ffb454' },
  w4: { tile: 'OBS', icon: 'video', from: '#a98bff', to: '#6d4bdb', color: '#b39bff' },
  w5: { tile: 'Discord', icon: 'account-voice', from: '#3fdcc0', to: '#168f86', color: '#35e0c2' },
  w8: { tile: 'Game', icon: 'movie', from: '#ff8370', to: '#cf4150', color: '#ff8a7a' },
} as const satisfies Record<string, { tile: string; icon: IconName; from: string; to: string; color: string }>
export type AppId = keyof typeof APPS

const tile = ({ icon, from, to }: (typeof APPS)[AppId]) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><defs><linearGradient id="g" x2="0" y2="1"><stop stop-color="${from}"/><stop offset="1" stop-color="${to}"/></linearGradient></defs><rect width="32" height="32" rx="8" fill="url(#g)"/><path transform="translate(5.2 5.2) scale(.9)" fill="#fff" d="${ICONS[icon]}"/></svg>`

/** 自己畫的桌布：夜空、光暈與三層山。 */
const WALLPAPER = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1600 1000" preserveAspectRatio="xMidYMid slice">
  <defs>
    <linearGradient id="sky" x2="0" y2="1"><stop stop-color="#1b1650"/><stop offset=".42" stop-color="#7a2f86"/><stop offset=".68" stop-color="#f2668b"/><stop offset=".86" stop-color="#ffb37a"/></linearGradient>
    <radialGradient id="teal"><stop stop-color="#27e3d0" stop-opacity=".95"/><stop offset="1" stop-color="#27e3d0" stop-opacity="0"/></radialGradient>
    <radialGradient id="blue"><stop stop-color="#3f7bff" stop-opacity=".95"/><stop offset="1" stop-color="#3f7bff" stop-opacity="0"/></radialGradient>
    <radialGradient id="sun"><stop stop-color="#fff1c9"/><stop offset=".22" stop-color="#ffd59a"/><stop offset="1" stop-color="#ff9a7a" stop-opacity="0"/></radialGradient>
    <linearGradient id="far" x2="0" y2="1"><stop stop-color="#8a3f8f"/><stop offset="1" stop-color="#4b2a78"/></linearGradient>
    <linearGradient id="mid" x2="0" y2="1"><stop stop-color="#4a2a7c"/><stop offset="1" stop-color="#231a55"/></linearGradient>
    <linearGradient id="near" x2="0" y2="1"><stop stop-color="#1d1a4c"/><stop offset="1" stop-color="#0c0f2b"/></linearGradient>
  </defs>
  <rect width="1600" height="1000" fill="url(#sky)"/>
  <ellipse cx="180" cy="240" rx="620" ry="420" fill="url(#teal)"/>
  <ellipse cx="820" cy="40" rx="640" ry="380" fill="url(#blue)"/>
  <circle cx="1220" cy="560" r="330" fill="url(#sun)"/>
  <path d="M0 720 C160 600 260 640 400 700 S700 560 860 660 1120 730 1260 640 1480 620 1600 690 V1000 H0Z" fill="url(#far)"/>
  <path d="M0 810 C200 700 340 790 520 770 S820 690 1000 780 1340 810 1600 740 V1000 H0Z" fill="url(#mid)"/>
  <path d="M0 900 C240 820 420 900 640 880 S1060 820 1240 890 1480 900 1600 860 V1000 H0Z" fill="url(#near)"/>
</svg>`

const CURSOR = `<svg xmlns="http://www.w3.org/2000/svg" width="26" height="26" viewBox="0 0 26 26"><path d="M4 2v18l4.6-4.3 3 6.9 3.4-1.5-3-6.7h6.4z" fill="#fff" stroke="#111" stroke-width="1.4" stroke-linejoin="round"/></svg>`

/** 分享預覽圖旁邊的文字。 */
export const socialText = ([title, note]: [string, string]) =>
  `<div class="social"><b class="name">Sound<i>Fader</i></b><p>${title}</p><small>${note}</small></div>`

const html = (window: Box, extra: string, url: string) => `<!doctype html>
<html>
  <head>
    <meta charset="UTF-8" />
    <meta name="color-scheme" content="dark" />
    <style>
      * { box-sizing: border-box; }
      body { margin: 0; overflow: hidden; color: #fff; font: 15px/1.4 'Segoe UI', 'Microsoft JhengHei UI', sans-serif; }
      .wallpaper, .wallpaper svg { position: fixed; inset: 0; width: 100%; height: 100%; }
      .window {
        position: absolute; left: ${window.x}px; top: ${window.y}px; width: ${window.width}px; height: ${window.height}px;
        border-radius: 10px; overflow: hidden; backdrop-filter: blur(36px) saturate(1.5);
        outline: 1px solid rgb(255 255 255 / .16); box-shadow: 0 24px 60px rgb(5 4 30 / .55), 0 4px 14px rgb(5 4 30 / .4);
      }
      iframe { display: block; width: 100%; height: 100%; border: 0; }
      .cursor { position: fixed; pointer-events: none; left: 0; top: 0; z-index: 9; display: none; filter: drop-shadow(0 2px 3px rgb(0 0 0 / .5)); }
      .caption {
        position: fixed; left: 0; right: 0; bottom: 14px; display: none; justify-content: center;
        span { padding: 5px 18px 6px; border-radius: 99px; background: rgb(10 12 30 / .78); font-size: 17px; font-weight: 600; }
      }
      .social { position: fixed; left: 56px; top: 0; bottom: 0; width: 400px; display: flex; flex-direction: column; justify-content: center; text-shadow: 0 2px 16px rgb(10 6 40 / .6); }
      .name { font-size: 58px; line-height: 1.1; i { color: #4df0d4; font-style: normal; } }
      .social p { margin: 18px 0 0; font-size: 31px; line-height: 1.25; font-weight: 600; }
      .social small { margin-top: 20px; font-size: 20px; }
    </style>
  </head>
  <body>
    <div class="wallpaper">${WALLPAPER}</div>
    ${extra}
    <div class="window"><iframe name="panel" src="${url}"></iframe></div>
    <div class="caption"><span></span></div>
    <div class="cursor">${CURSOR}</div>
  </body>
</html>`

/** 每支推桿平常有多大聲，以及跳動的樣子；週期都能整除 `LOOP`，接回開頭時才不會跳。 */
export const LOOP = 10
const seed = (id: string) => [...id].reduce((sum, letter) => (sum * 31 + letter.charCodeAt(0)) % 997, 7)
function levelAt(id: string, time: number): [number, number] {
  const from = seed(id.split('@')[0])
  const wave = (cycles: number, shift: number) => Math.sin(((time * cycles) / LOOP + (from * shift) / 97) * 2 * Math.PI)
  const beat = 3.2 * wave(7 + (from % 4), 1) + 3.2 * wave(17 + (from % 5), 2) + 2.6 * wave(31 + (from % 7), 3)
  const spread = 1.4 * wave(5, 4)
  return [-8 + beat + spread, -8 + beat - spread]
}

interface State {
  faders: Record<string, { id: string; group: string; master: boolean; db: number | '-inf' | null; silent: boolean; listed: boolean; hidden: boolean; availability: string }>
}

/** 依推桿目前的音量算出每支的電平；總輸出是底下的總和。 */
function levelsOf({ faders }: State, time: number): StillLevels {
  const levels: Record<string, number[]> = {}
  const power = (db: number) => 10 ** (db / 10)
  const all = Object.values(faders)
  const gain = (fader: State['faders'][string]) => (fader.silent || typeof fader.db !== 'number' ? -Infinity : fader.db)
  for (const fader of all.filter((one) => !one.master)) {
    const plays = fader.listed && !fader.hidden && fader.availability === 'active'
    levels[fader.id] = levelAt(fader.id, time).map((db) => (plays ? db + gain(fader) : -Infinity))
  }
  for (const master of all.filter((one) => one.master)) {
    const members = all.filter((one) => !one.master && one.group === master.group)
    levels[master.id] = [0, 1].map((side) => {
      const sum = members.reduce((total, { id }) => total + power(levels[id][side]), 0)
      // 留在過載以下
      return Math.min(-1.5, 10 * Math.log10(sum) - 2 + gain(master))
    })
  }
  return levels
}

/** 接入 Windows 音效，並把程式、圖示與裝置換成一般的名稱。 */
export async function dress(panel: Page | Frame, words: Words) {
  const tiles = Object.fromEntries(Object.values(APPS).map((app) => [app.tile, tile(app)]))
  const looks = Object.entries(APPS).map(([id, { color }]) => ({ id, name: words.apps[id as AppId], color }))
  await panel.evaluate(
    async ({ tiles, looks, words }) => {
      const core = window.fakeCore
      const request = core.request.bind(core) as (method: string, params: object) => Promise<unknown>
      core.request = ((method: string, params: { icon?: string }) =>
        method === 'plugin.icon' && params.icon! in tiles
          ? Promise.resolve({ type: 'image/svg+xml', data: btoa(tiles[params.icon!]) })
          : request(method, params)) as typeof core.request
      core.setWindows(true)
      for (const [id, name] of Object.entries(words.outputs)) core.setDeviceName(id, name)
      for (const [id, icon] of [['ws3', 'monitor'], ['win', 'monitor'], ['vmic', 'microphone'], ['phone', 'cellphone']]) core.setIcon(id, icon)
      for (const look of looks) await request('fader.update', look)
      for (const [id, name] of Object.entries(words.sources)) await request('source.update', { id, name })
      core.change('faders', 'w8', { source: 'Movies', icon: { plugin: 'windows', id: 'Game' } })
      for (const id of ['w6', 'w7']) await request('fader.update', { id, hidden: true })
    },
    { tiles, looks, words },
  )
}

export class Stage {
  readonly page: Page
  readonly panel: Frame
  #window: Box
  #time = 0
  #at = { x: 0, y: 0 }

  private constructor(page: Page, panel: Frame, window: Box) {
    this.page = page
    this.panel = panel
    this.#window = window
  }

  /** 時間停住，只由 {@link pass} 推進，每次產生的畫面才會相同。 */
  static async open(browser: Browser, { locale }: Words, size: Size, window: Box, scale: number, extra = '', prepare?: (page: Page) => Promise<unknown>, url = PANEL_URL) {
    const file = path.join(path.dirname(PREVIEW_FILE), 'readme-stage.html')
    writeFileSync(file, html(window, extra, url))
    const page = await browser.newPage({ ...PAGE, locale, viewport: size, deviceScaleFactor: scale })
    await page.clock.install({ time: NOW })
    await preparePanel(page)
    await prepare?.(page)
    await page.goto(`file:///${file.replaceAll('\\', '/')}`)
    const panel = page.frame('panel')!
    await panel.locator('[data-channel]').first().waitFor()
    await page.clock.pauseAt(new Date(NOW.getTime() + 60_000))
    return new Stage(page, panel, window)
  }

  /** 擺好裝置、程式與按鈕。`matrix` 決定有沒有接上 Matrix。 */
  async furnish(words: Words, { matrix, background = 'acrylic', dim = 12 }: { matrix: boolean; background?: 'acrylic' | 'solid'; dim?: number }) {
    await dress(this.panel, words)
    await this.panel.evaluate(
      async ({ words, matrix, background, dim }) => {
        const core = window.fakeCore
        const request = core.request.bind(core) as (method: string, params: object) => Promise<unknown>
        await request('fader.update', { id: 'w4', hidden: false })
        for (const id of ['w3', 'w8']) core.change('faders', id, { availability: 'active' })
        await request('fader.order', { group: 'ws', ids: ['w2', 'w1', 'w3', 'w4', 'ws'] })
        for (const [id, db] of Object.entries({ w2: -8, w1: -4, w3: -6, w4: -12, w5: -3, w8: -5, ws: 0, ws2: -6, ws3: -9 })) await request('fader.set', { id, db })
        if (!matrix) await request('plugin.disable', { id: 'matrix' })
        else await request('group.order', { ids: ['ws', 'ws2', 'ws3', 'dac', 'win', 'vmic', 'phone'] })

        for (const id of ['micall', 'outall', 'restart', 'listen']) await request('pad.remove', { id })
        const style = { size: 14, bold: false, italic: false, align: 'center', color: null, background: null }
        const pads = [
          [words.pads.meeting, { type: 'set', until: 'press', items: [{ faders: ['w1'], db: -30 }, { faders: ['w3'], mute: true }, { faders: ['w4'], db: -2 }] }],
          [words.pads.night, { type: 'set', until: 'press', items: [{ faders: ['ws'], db: -18 }] }],
          [words.pads.mute, { type: 'set', until: 'press', items: [{ kind: 'soundfader/master', mute: true }] }],
          [words.pads.listen, {
            type: 'choose',
            choices: words.modes.map((name, index) => ({ name, function: { type: 'set', until: 'stay', items: [{ faders: ['ws'], db: [0, -6, -18][index] }] } })),
          }],
        ] as const
        for (const [index, [text, fn]] of pads.entries()) await request('pad.add', { x: index * 2, y: 0, w: 2, h: 1, text, style, function: fn })
        window.panel.updateSettings({ background: { source: background, acrylic: { dim } } })
        window.panel.selectGroup('ws')
      },
      { words, matrix, background, dim },
    )
    await this.pass(0)
  }

  /** 推進幾秒，音量表跟著跳動。 */
  async pass(seconds: number) {
    const frames = Math.max(1, Math.round(seconds * 30))
    // 一開始先跑一小段，峰值線才在該在的位置
    for (let frame = 0; frame < (seconds === 0 ? 45 : frames); frame++) {
      const time = seconds === 0 ? this.#time - (45 - frame) / 30 : (this.#time += seconds / frames)
      const state = (await this.panel.evaluate(() => window.fakeCore.request('state.get', {}))) as unknown as State
      await this.panel.evaluate((levels) => window.fakeCore.holdLevels(levels), levelsOf(state, time))
      await this.page.clock.runFor(33)
    }
  }

  /** 面板裡的元件在舞台上的位置。 */
  async boxOf(selector: string): Promise<Box> {
    const box = await this.panel.locator(selector).first().boundingBox()
    if (!box) throw new Error(`畫面上沒有 ${selector}`)
    return box
  }

  async middleOf(selector: string) {
    const { x, y, width, height } = await this.boxOf(selector)
    return { x: x + width / 2, y: y + height / 2 }
  }

  get at() {
    return this.#at
  }

  /** 移動滑鼠與畫上去的指標。 */
  async point(x: number, y: number) {
    this.#at = { x, y }
    await this.page.mouse.move(x, y)
    await this.page.evaluate(([left, top]) => {
      const cursor = document.querySelector<HTMLElement>('.cursor')!
      Object.assign(cursor.style, { display: 'block', transform: `translate(${left - 4}px, ${top - 2}px)` })
    }, [x, y])
  }

  caption = (text: string | null) =>
    this.page.evaluate((to) => {
      const caption = document.querySelector<HTMLElement>('.caption')!
      caption.style.display = to ? 'flex' : 'none'
      caption.firstElementChild!.textContent = to
    }, text)

  /** 顯示或收起視窗；正式程式沒有動畫，直接出現。 */
  show = (visible: boolean) =>
    this.page.evaluate((to) => (document.querySelector<HTMLElement>('.window')!.style.visibility = to ? 'visible' : 'hidden'), visible)

  /** 視窗縮成內容的高度，下緣不動。 */
  async shrinkDown(selector: string) {
    const { height } = await this.boxOf(selector)
    this.#window = { ...this.#window, y: this.#window.y + this.#window.height - height, height }
    await this.page.evaluate(({ y, height }) => {
      Object.assign(document.querySelector<HTMLElement>('.window')!.style, { top: `${y}px`, height: `${height}px` })
    }, this.#window)
  }

  /** 視窗縮成內容的高度，下面留和上面一樣寬的桌布。 */
  async shrinkTo(selector: string) {
    const { height } = await this.boxOf(selector)
    const { x, y, width } = this.#window
    this.#window = { x, y, width, height }
    await this.page.setViewportSize({ width: this.page.viewportSize()!.width, height: Math.ceil(height + 2 * y) })
    await this.page.evaluate((to) => (document.querySelector<HTMLElement>('.window')!.style.height = `${to}px`), height)
  }

  /** 視窗在舞台上的範圍。 */
  get window() {
    return this.#window
  }
}
