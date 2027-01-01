/** 和模擬頁比對的畫面。每個畫面寫出兩邊各自要怎麼設定，音量與時間都固定。 */
import type { StillLevels } from '../../ui/state/fake/core.ts'

/** 模擬頁內部的狀態，由 capture-mockup.ts 開放給這裡使用。 */
export interface Mockup {
  // 模擬頁是沒有型別的單一檔案
  state: any
  actions: Record<string, (...args: any[]) => void>
  post: (kind: string, level: string) => void
  syncWindows: (on: boolean) => void
  addManyOutputs: () => void
  press: (pad: any) => void
  /** 選一種排法並改它的選項；沒寫的沿用切換前的。 */
  layout: (kind: 'list' | 'tabs' | 'flow' | 'free', options?: Record<string, unknown>) => void
  style: (kind: 'in' | 'split' | 'slim' | 'knob', options?: Record<string, unknown>) => void
  render: () => void
}

declare global {
  interface Window {
    mockup: Mockup
    /** 模擬頁的設定頁。 */
    V63: { N: { ex: { added: boolean }; look: object } }
  }
}

export interface Scene {
  name: string
  width: number
  height: number
  levels: StillLevels
  /** 在頁面內執行，不能使用外面的變數。 */
  mockup: () => void
  ours: () => void | Promise<void>
  /** 兩邊都用滑鼠執行的操作，值是各自的選擇器。 */
  click?: { mockup: string; ours: string; button?: 'right' }
  /** 容許的不同像素數，沒寫時見 mockup.spec.ts。 */
  allowedPixels?: number
  /** 下方工具列兩邊原本就不同，這個畫面不比對它。 */
  withoutToolbar?: true
}

/** 左右不同、沒有過載。 */
const LEVELS: StillLevels = {
  f1: [-28, -28],
  f2: [-18, -24],
  f3: [-32, -26],
  f4: [-22, -27],
  dac: [-14, -17],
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
}

/** 總輸出與其中兩支推桿過載。 */
const OVERLOAD: StillLevels = { ...LEVELS, f2: [2, -6], f4: [1, 1], dac: [6, 3] }

const nothing = () => {}

/** 清單與分頁上的其他輸出也要有音量。 */
const MANY: StillLevels = { ...LEVELS, m2: [-26, -29], ws: [-13, -15], ws2: [-31, -28], ws4: [-40, -44] }

const many = {
  mockup: () => window.mockup.addManyOutputs(),
  ours: () => {
    window.fakeCore.addManyOutputs()
    window.panel.selectGroup('dac')
  },
}

export const SCENES: Scene[] = [
  { name: 'list-vertical', width: 900, height: 700, levels: LEVELS, mockup: nothing, ours: nothing },
  {
    name: 'list-horizontal',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => window.mockup.layout('list', { dir: 'h' }),
    ours: () => window.useView('single', 'horizontal'),
  },
  { name: 'list-vertical-smallest', width: 400, height: 520, levels: LEVELS, mockup: nothing, ours: nothing },
  {
    name: 'list-horizontal-smallest',
    width: 400,
    height: 520,
    levels: LEVELS,
    mockup: () => window.mockup.layout('list', { dir: 'h' }),
    ours: () => window.useView('single', 'horizontal'),
  },
  { name: 'list-many', width: 1180, height: 800, levels: MANY, ...many },
  {
    // 放不下的排法按鈕，正式版會收起來
    name: 'list-many-smallest',
    width: 400,
    height: 520,
    levels: MANY,
    withoutToolbar: true,
    mockup: () => window.mockup.addManyOutputs(),
    ours: () => {
      window.fakeCore.addManyOutputs()
      window.panel.selectGroup('dac')
    },
  },
  {
    name: 'list-right-icons-only',
    width: 960,
    height: 700,
    levels: MANY,
    mockup: () => {
      window.mockup.addManyOutputs()
      window.mockup.layout('list', { pos: 'right', lw: 64 })
    },
    ours: () => {
      window.fakeCore.addManyOutputs()
      window.panel.selectGroup('dac')
      window.useLayout('list', { side: 'right', listWidth: 64 })
    },
  },
  {
    name: 'list-together',
    width: 1180,
    height: 800,
    levels: MANY,
    mockup: () => {
      window.mockup.addManyOutputs()
      window.mockup.actions.add62(0, 'win')
    },
    ours: () => {
      window.fakeCore.addManyOutputs()
      window.panel.selectGroup('dac')
      window.panel.saveShared('soundfader.layouts/list', { version: 1, open: ['dac', 'win'], folded: [] })
    },
  },
  {
    // 收起來的輸出過載時，分段標題也變紅
    name: 'list-section-folded',
    width: 900,
    height: 700,
    levels: { ...MANY, ws2: [2, 1] },
    mockup: () => {
      window.mockup.addManyOutputs()
      window.mockup.actions.sec61(0, 'Windows')
    },
    ours: () => {
      window.fakeCore.addManyOutputs()
      window.panel.selectGroup('dac')
      window.panel.saveShared('soundfader.layouts/list', { version: 1, open: [], folded: ['windows'] })
    },
  },
  {
    name: 'list-muted-overload',
    width: 900,
    height: 700,
    levels: { ...LEVELS, f5: [2, 1], win: [3, 3] },
    mockup: () => {
      const { outs } = window.mockup.state
      for (const output of outs) output.mute = output.id === 'phone'
    },
    ours: () => window.panel.setMute('phone', true),
  },
  {
    name: 'flow-horizontal',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => window.mockup.layout('flow', { dir: 'h' }),
    ours: () => window.useView('overview'),
  },
  {
    name: 'flow-vertical',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => window.mockup.layout('flow', { dir: 'v' }),
    ours: () => window.useView('overview', 'vertical'),
  },
  {
    name: 'flow-horizontal-narrow',
    width: 640,
    height: 700,
    levels: LEVELS,
    mockup: () => window.mockup.layout('flow', { dir: 'h' }),
    ours: () => window.useView('overview'),
  },
  {
    name: 'flow-vertical-narrow',
    width: 520,
    height: 700,
    levels: LEVELS,
    mockup: () => window.mockup.layout('flow', { dir: 'v' }),
    ours: () => window.useView('overview', 'vertical'),
  },
  {
    name: 'flow-horizontal-one-column',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => window.mockup.layout('flow', { dir: 'h', cols: 1 }),
    ours: () => window.useLayout('flow', { columns: '1' }),
  },
  {
    // 放不下時往下捲動，最後一列露出一部分
    name: 'flow-vertical-many',
    width: 1180,
    height: 800,
    levels: MANY,
    // 模擬頁沒有箭頭的標題會提早截斷
    allowedPixels: 500,
    mockup: () => {
      window.mockup.addManyOutputs()
      window.mockup.layout('flow', { dir: 'v' })
    },
    ours: () => {
      window.fakeCore.addManyOutputs()
      window.useView('overview', 'vertical')
    },
  },
  {
    name: 'flow-vertical-fixed-height',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => window.mockup.layout('flow', { dir: 'v', hv: 300 }),
    ours: () => window.useLayout('flow', { direction: 'vertical', verticalHeight: 300 }),
  },
  {
    name: 'flow-horizontal-fixed-height',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => window.mockup.layout('flow', { dir: 'h', hr: 80 }),
    ours: () => window.useLayout('flow', { horizontalHeight: 80 }),
  },
  {
    name: 'grid-horizontal',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => window.mockup.layout('free', { dir: 'h' }),
    ours: () => window.useLayout('grid'),
  },
  {
    name: 'tabs-horizontal',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => window.mockup.layout('tabs', { dir: 'h' }),
    ours: () => window.useLayout('tabs', { direction: 'horizontal' }),
  },
  {
    name: 'tabs-many',
    width: 900,
    height: 700,
    levels: MANY,
    mockup: () => {
      window.mockup.addManyOutputs()
      window.mockup.layout('tabs')
    },
    ours: () => {
      window.fakeCore.addManyOutputs()
      window.panel.selectGroup('dac')
      window.useLayout('tabs')
    },
  },
  {
    name: 'fold-horizontal',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      window.mockup.syncWindows(true)
      const { state } = window.mockup
      window.mockup.layout('flow', { dir: 'h' })
      for (const output of state.outs) output.fold = ['dac', 'phone'].includes(output.id)
    },
    ours: () => {
      window.fakeCore.setWindows(true)
      window.useView('overview')
      window.panel.setFolded(['dac', 'phone'], true)
    },
  },
  {
    // 總輸出過載，裡面有推桿獨奏
    name: 'fold-vertical-solo-overload',
    width: 1180,
    height: 800,
    levels: { ...LEVELS, dac: [2, 1], win: [3, 3] },
    mockup: () => {
      const { state } = window.mockup
      window.mockup.layout('flow', { dir: 'v' })
      for (const output of state.outs) output.fold = output.id !== 'vmic'
      state.fad[1].solo = true
    },
    ours: () => {
      window.useView('overview', 'vertical')
      window.panel.setFolded(['dac', 'win', 'phone'], true)
      window.panel.setSolo('f2', true)
    },
  },
  {
    name: 'fold-all-vertical',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      const { state } = window.mockup
      window.mockup.layout('flow', { dir: 'v' })
      for (const output of state.outs) output.fold = true
    },
    ours: () => {
      window.useView('overview', 'vertical')
      window.panel.setFolded(['dac', 'win', 'vmic', 'phone'], true)
    },
  },
  {
    // 編輯時的按鈕間距和模擬頁差 3px
    name: 'edit-overview',
    width: 1180,
    height: 800,
    levels: LEVELS,
    withoutToolbar: true,
    mockup: () => {
      const { state } = window.mockup
      window.mockup.layout('flow', { dir: 'v' })
      state.edit = true
    },
    ours: () => {
      window.useView('overview', 'vertical')
      window.panel.editor.enter()
    },
  },
  {
    name: 'fold-smallest',
    width: 400,
    height: 520,
    levels: LEVELS,
    mockup: () => {
      const { state } = window.mockup
      window.mockup.layout('flow', { dir: 'h' })
      for (const output of state.outs) output.fold = output.id !== 'win'
    },
    ours: () => {
      window.useView('overview')
      window.panel.setFolded(['dac', 'vmic', 'phone'], true)
    },
  },
  {
    name: 'fold-menu',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      const { state } = window.mockup
      window.mockup.layout('flow', { dir: 'h' })
      for (const output of state.outs) output.fold = output.id !== 'dac'
    },
    ours: () => {
      window.useView('overview')
      window.panel.setFolded(['win', 'vmic', 'phone'], true)
    },
    click: { mockup: '.card:has([data-list=dac]) h3', ours: '[data-group=dac] h3', button: 'right' },
  },
  {
    name: 'meter-separate-vertical',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => window.mockup.style('split', { channels: 'split' }),
    ours: () => window.useStyle('beside', { channels: 'split' }),
  },
  {
    name: 'meter-separate-horizontal',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.style('split', { channels: 'split' })
      window.mockup.layout('list', { dir: 'h' })
    },
    ours: () => {
      window.useStyle('beside', { channels: 'split' })
      window.useView('single', 'horizontal')
    },
  },
  {
    name: 'meter-first-vertical',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => window.mockup.style('slim', { channels: 'split' }),
    ours: () => window.useStyle('meter', { channels: 'split' }),
  },
  {
    name: 'meter-first-horizontal',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.style('slim')
      window.mockup.layout('list', { dir: 'h' })
    },
    ours: () => {
      window.useStyle('meter')
      window.useView('single', 'horizontal')
    },
  },
  {
    name: 'meter-separate-overview',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      window.mockup.style('split')
      window.mockup.layout('flow', { dir: 'v' })
    },
    ours: () => {
      window.useStyle('beside')
      window.useView('overview', 'vertical')
    },
  },
  {
    name: 'cap-line-no-ticks',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.style('in', { cap: 'line', ticks: false })
      window.mockup.state.so = false
    },
    ours: () => {
      window.useStyle('inside', { cap: 'line', ticks: false })
      window.panel.updateSettings({ soloButton: false })
    },
  },
  {
    name: 'cap-arrows-horizontal',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.style('in', { cap: 'arrows' })
      window.mockup.layout('list', { dir: 'h' })
    },
    ours: () => {
      window.useStyle('inside', { cap: 'arrows' })
      window.useView('single', 'horizontal')
    },
  },
  {
    name: 'cap-arrows-vertical',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => window.mockup.style('in', { cap: 'arrows' }),
    ours: () => window.useStyle('inside', { cap: 'arrows' }),
  },
  {
    name: 'title-icon-and-text',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => window.mockup.style('in', { title: 'both' }),
    ours: () => window.panel.look.setStyleOption('title', 'both'),
  },
  {
    name: 'title-icon-overview',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      window.mockup.style('in', { title: 'icon' })
      window.mockup.layout('flow', { dir: 'h' })
    },
    ours: () => {
      window.panel.look.setStyleOption('title', 'icon')
      window.useView('overview')
    },
  },
  {
    name: 'muted-solo-overload',
    width: 900,
    height: 700,
    levels: OVERLOAD,
    mockup: () => {
      const { fad } = window.mockup.state
      fad[0].mute = true
      fad[1].solo = fad[3].solo = true
    },
    ours: () => {
      window.panel.setMute('f1', true)
      window.panel.setSolo('f2', true)
      window.panel.setSolo('f4', true)
    },
  },
  {
    name: 'overload-subtle-horizontal',
    width: 900,
    height: 700,
    levels: OVERLOAD,
    mockup: () => {
      window.mockup.style('in', { effects: 'subtle' })
      window.mockup.layout('list', { dir: 'h' })
    },
    ours: () => {
      window.useStyle('inside', { effects: 'subtle' })
      window.useView('single', 'horizontal')
    },
  },
  {
    name: 'overload-off',
    width: 900,
    height: 700,
    levels: OVERLOAD,
    mockup: () => window.mockup.style('in', { effects: 'off' }),
    ours: () => window.useStyle('inside', { effects: 'off' }),
  },
  {
    name: 'plugin-offline',
    width: 900,
    height: 700,
    levels: {},
    mockup: () => {
      window.mockup.state.offline = true
      window.mockup.post('off', 'wn')
    },
    ours: () => window.fakeCore.setOffline(true),
  },
  {
    name: 'gain-limited',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      const { state } = window.mockup
      state.limit = true
      for (const item of [...state.fad, ...state.outs]) item.gain = Math.min(0, item.gain)
      window.mockup.post('lim', 'wn')
    },
    ours: () => window.fakeCore.setLimited(true),
  },
  {
    name: 'pads-active',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      const { state, press } = window.mockup
      press(state.pads[0])
      press(state.pads[2])
    },
    ours: () => {
      window.panel.pressPad('micall')
      window.panel.pressPad('restart')
    },
  },
  {
    name: 'pads-collapsed',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.press(window.mockup.state.pads[0])
      window.mockup.state.po = false
    },
    ours: () => {
      window.panel.pressPad('micall')
      window.panel.fold('pads', true)
    },
  },
  {
    name: 'pad-menu',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: nothing,
    ours: nothing,
    click: { mockup: '[data-pad=listen]', ours: '[data-pad=listen]' },
  },
  {
    name: 'channel-menu',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: nothing,
    ours: nothing,
    click: { mockup: '[data-s=f2] .nm', ours: '[data-channel=f2] .title' },
  },
  {
    name: 'message-toast',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.state.fail = true
      window.mockup.post('pf', 'wn')
    },
    ours: () => window.fakeCore.fail(true),
  },
  {
    name: 'message-center',
    width: 900,
    height: 700,
    levels: {},
    mockup: () => {
      window.mockup.state.offline = true
      window.mockup.post('off', 'wn')
    },
    ours: () => window.fakeCore.setOffline(true),
    click: { mockup: '.bell', ours: '[data-opens=messages]' },
  },
  {
    name: 'message-center-empty',
    width: 400,
    height: 520,
    levels: LEVELS,
    mockup: nothing,
    ours: nothing,
    click: { mockup: '.bell', ours: '[data-opens=messages]' },
  },
  {
    name: 'windows-single',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.syncWindows(true)
      window.mockup.state.out = 'ws'
    },
    ours: () => {
      window.fakeCore.setWindows(true)
      window.panel.selectGroup('ws')
    },
  },
  {
    name: 'windows-overview',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      window.mockup.syncWindows(true)
      window.mockup.layout('flow', { dir: 'h' })
    },
    ours: () => {
      window.fakeCore.setWindows(true)
      window.useView('overview')
    },
  },
  {
    name: 'language-zh-cn',
    width: 640,
    height: 640,
    levels: LEVELS,
    mockup: () => (window.mockup.state.lang = 1),
    ours: () => window.panel.updateSettings({ language: 'zh-CN' }),
  },
  {
    name: 'language-ja',
    width: 640,
    height: 640,
    levels: LEVELS,
    mockup: () => (window.mockup.state.lang = 2),
    ours: () => window.panel.updateSettings({ language: 'ja' }),
  },
  {
    name: 'language-en',
    width: 440,
    height: 640,
    levels: LEVELS,
    mockup: () => (window.mockup.state.lang = 3),
    ours: () => window.panel.updateSettings({ language: 'en' }),
  },
  {
    // 背景的示意圖兩邊用不同的風景，不比對
    name: 'settings-appearance',
    width: 900,
    height: 1040,
    levels: LEVELS,
    mockup: () => {
      window.mockup.syncWindows(true)
      window.V63.N.ex.added = false
      Object.assign(window.mockup.state, { ls: true, page: 'settings', tab: 'look' })
      const hide = document.createElement('style')
      hide.textContent = '.pk63 i { visibility: hidden }'
      document.head.append(hide)
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=appearance]')!.click()
      await new Promise(requestAnimationFrame)
      for (const picture of document.querySelectorAll<HTMLElement>('.tiles i')) picture.style.visibility = 'hidden'
    },
  },
  {
    name: 'settings-appearance-narrow',
    width: 400,
    height: 640,
    levels: LEVELS,
    withoutToolbar: true,
    mockup: () => {
      window.mockup.syncWindows(true)
      window.V63.N.ex.added = false
      Object.assign(window.mockup.state, { ls: true, page: 'settings', tab: 'look' })
      const hide = document.createElement('style')
      hide.textContent = '.pk63 i { visibility: hidden }'
      document.head.append(hide)
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=appearance]')!.click()
      await new Promise(requestAnimationFrame)
      for (const picture of document.querySelectorAll<HTMLElement>('.tiles i')) picture.style.visibility = 'hidden'
    },
  },
  {
    // 區塊深淺；壓暗到底，兩邊看不到後面
    name: 'settings-layers',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.syncWindows(true)
      window.V63.N.ex.added = false
      Object.assign(window.V63.N.look, { acrylic: { dim: 100 }, layers: { content: -60, card: 12, button: -35 } })
      Object.assign(window.mockup.state, { ls: true, bg: 'acrylic', page: 'settings', tab: 'look' })
      const hide = document.createElement('style')
      hide.textContent = '.pk63 i { visibility: hidden }'
      document.head.append(hide)
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
      window.panel.updateSettings({ background: { source: 'acrylic', acrylic: { dim: 100 }, layers: { content: -60, card: 12 } } })
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=appearance]')!.click()
      await new Promise(requestAnimationFrame)
      for (const picture of document.querySelectorAll<HTMLElement>('.tiles i')) picture.style.visibility = 'hidden'
    },
  },
  {
    name: 'settings-general',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.syncWindows(true)
      window.V63.N.ex.added = false
      Object.assign(window.mockup.state, { ls: true, page: 'settings', tab: 'gen', boot: false })
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
      // 基準圖是舊的預設
      window.panel.updateSettings({ closeToTray: false })
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=general]')!.click()
    },
  },
  {
    name: 'settings-general-narrow',
    width: 400,
    height: 640,
    levels: LEVELS,
    withoutToolbar: true,
    mockup: () => {
      window.mockup.syncWindows(true)
      window.V63.N.ex.added = false
      Object.assign(window.mockup.state, { ls: true, page: 'settings', tab: 'gen', boot: false })
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
      // 基準圖是舊的預設
      window.panel.updateSettings({ closeToTray: false })
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=general]')!.click()
    },
  },
  {
    // 兩邊隱藏的程式不同，所以都改成沒有隱藏
    name: 'settings-plugin',
    width: 900,
    height: 700,
    levels: LEVELS,
    // 模擬頁替插件的設定加了圖示，插件的設定沒有這個欄位
    allowedPixels: 300,
    mockup: () => {
      window.mockup.syncWindows(true)
      for (const fader of window.mockup.state.fad) fader.hid = false
      window.V63.N.ex.added = false
      Object.assign(window.mockup.state, { ls: true, page: 'settings', tab: 'p_ws' })
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
      for (const { id, hidden } of Object.values(window.panel.snapshot.faders)) {
        if (hidden) await window.fakeCore.request('fader.update', { id, hidden: false })
      }
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page="plugin:windows"]')!.click()
    },
  },
  {
    name: 'settings-ai-narrow',
    width: 400,
    height: 640,
    levels: LEVELS,
    withoutToolbar: true,
    mockup: () => {
      window.mockup.syncWindows(true)
      window.V63.N.ex.added = false
      Object.assign(window.mockup.state, { ls: true, page: 'settings', tab: 'ai' })
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=aiPage]')!.click()
    },
  },
  {
    name: 'accent-align-right',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.state.acc = '#a78bfa'
      window.mockup.layout('list', { al: 'right' })
    },
    ours: () => {
      window.panel.updateSettings({ accent: '#a78bfa' })
      window.useLayout('list', { faderAlign: 'right' })
    },
  },
  {
    // 模擬頁的分頁只看各輸出自己的標題設定，所以逐一設定；推桿也跟著設定
    name: 'tabs-icon-and-text',
    width: 1180,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.style('in', { title: 'both' })
      window.mockup.layout('tabs')
      for (const output of window.mockup.state.outs) output.tm = 'both'
    },
    ours: () => {
      window.panel.look.setStyleOption('title', 'both')
      window.useLayout('tabs')
    },
  },
  // 使用教學的每一步；數字是按幾次「下一步」
  {
    name: 'tour-fader',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.actions.tour()
      window.mockup.render()
    },
    ours: async () => {
      window.fakeCore.startTour()
      await window.tourStep(0)
    },
  },
  {
    name: 'tour-fader-horizontal',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.layout('list', { dir: 'h' })
      window.mockup.actions.tour()
      window.mockup.render()
    },
    ours: async () => {
      window.useView('single', 'horizontal')
      window.fakeCore.startTour()
      await window.tourStep(0)
    },
  },
  {
    name: 'tour-fader-smallest',
    width: 400,
    height: 520,
    levels: LEVELS,
    mockup: () => {
      window.mockup.actions.tour()
      window.mockup.render()
    },
    ours: async () => {
      window.fakeCore.startTour()
      await window.tourStep(0)
    },
  },
  {
    name: 'tour-hide',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.actions.tour()
      window.mockup.render()
      for (let step = 0; step < 1; step++) {
        window.mockup.actions.tnext()
        window.mockup.render()
      }
    },
    ours: async () => {
      window.fakeCore.startTour()
      await window.tourStep(1)
    },
  },
  {
    name: 'tour-outputs',
    width: 620,
    height: 520,
    levels: LEVELS,
    mockup: () => {
      window.mockup.actions.tour()
      window.mockup.render()
      for (let step = 0; step < 2; step++) {
        window.mockup.actions.tnext()
        window.mockup.render()
      }
    },
    ours: async () => {
      window.fakeCore.startTour()
      await window.tourStep(2)
    },
  },
  {
    name: 'tour-view',
    width: 400,
    height: 520,
    levels: LEVELS,
    mockup: () => {
      window.mockup.actions.tour()
      window.mockup.render()
      for (let step = 0; step < 3; step++) {
        window.mockup.actions.tnext()
        window.mockup.render()
      }
    },
    ours: async () => {
      window.fakeCore.startTour()
      await window.tourStep(3)
    },
  },
  {
    name: 'tour-edit',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.actions.tour()
      window.mockup.render()
      for (let step = 0; step < 4; step++) {
        window.mockup.actions.tnext()
        window.mockup.render()
      }
    },
    ours: async () => {
      window.fakeCore.startTour()
      await window.tourStep(4)
    },
  },
  {
    name: 'tour-settings',
    width: 400,
    height: 520,
    levels: LEVELS,
    mockup: () => {
      window.mockup.actions.tour()
      window.mockup.render()
      for (let step = 0; step < 5; step++) {
        window.mockup.actions.tnext()
        window.mockup.render()
      }
    },
    ours: async () => {
      window.fakeCore.startTour()
      await window.tourStep(5)
    },
  },
]
