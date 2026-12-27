/** 和模擬頁比對的畫面。每個畫面寫出兩邊各自要怎麼設定，音量與時間都固定。 */
import type { StillLevels } from '../../ui/state/fake/core.ts'

/** 模擬頁內部的狀態，由 capture-mockup.ts 開放給這裡使用。 */
export interface Mockup {
  // 模擬頁是沒有型別的單一檔案
  state: any
  actions: Record<string, (...args: any[]) => void>
  post: (kind: string, level: string) => void
  syncWindows: (on: boolean) => void
  press: (pad: any) => void
  render: () => void
}

declare global {
  interface Window {
    mockup: Mockup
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
  click?: { mockup: string; ours: string }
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

export const SCENES: Scene[] = [
  { name: 'single-vertical', width: 900, height: 700, levels: LEVELS, mockup: nothing, ours: nothing },
  {
    name: 'single-horizontal',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => (window.mockup.state.dirs.focus = 'h'),
    ours: () => window.panel.updateSettings({ directions: { single: 'horizontal' } }),
  },
  {
    name: 'overview-horizontal',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => (window.mockup.state.view = 'all'),
    ours: () => window.panel.updateSettings({ view: 'overview' }),
  },
  {
    name: 'overview-vertical',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      window.mockup.state.view = 'all'
      window.mockup.state.dirs.all = 'v'
    },
    ours: () => window.panel.updateSettings({ view: 'overview', directions: { overview: 'vertical' } }),
  },
  { name: 'single-vertical-smallest', width: 400, height: 520, levels: LEVELS, mockup: nothing, ours: nothing },
  {
    name: 'single-horizontal-smallest',
    width: 400,
    height: 520,
    levels: LEVELS,
    mockup: () => (window.mockup.state.dirs.focus = 'h'),
    ours: () => window.panel.updateSettings({ directions: { single: 'horizontal' } }),
  },
  {
    name: 'overview-horizontal-narrow',
    width: 640,
    height: 700,
    levels: LEVELS,
    mockup: () => (window.mockup.state.view = 'all'),
    ours: () => window.panel.updateSettings({ view: 'overview' }),
  },
  {
    // 三欄卡片放不下夠長的推桿，整個畫面改成只留圖示
    name: 'overview-horizontal-icons-only',
    width: 940,
    height: 700,
    levels: LEVELS,
    mockup: () => (window.mockup.state.view = 'all'),
    ours: () => window.panel.updateSettings({ view: 'overview' }),
  },
  {
    // 每列 4 組時卡片很窄，推桿改成兩行排列
    name: 'overview-horizontal-four-columns',
    width: 760,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { view: 'all', cols: '4' }),
    ours: () => window.panel.updateSettings({ view: 'overview', columns: 4 }),
  },
  {
    name: 'overview-vertical-narrow',
    width: 520,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.state.view = 'all'
      window.mockup.state.dirs.all = 'v'
    },
    ours: () => window.panel.updateSettings({ view: 'overview', directions: { overview: 'vertical' } }),
  },
  {
    name: 'overview-vertical-two-columns',
    width: 760,
    height: 900,
    levels: LEVELS,
    mockup: () => {
      Object.assign(window.mockup.state, { view: 'all', cols: '2' })
      window.mockup.state.dirs.all = 'v'
    },
    ours: () => window.panel.updateSettings({ view: 'overview', columns: 2, directions: { overview: 'vertical' } }),
  },
  {
    name: 'overview-vertical-fixed-height',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      Object.assign(window.mockup.state, { view: 'all', hv: 300, hp: true })
      window.mockup.state.dirs.all = 'v'
    },
    ours: () =>
      window.panel.updateSettings({ view: 'overview', directions: { overview: 'vertical' }, heights: { vertical: 300 } }),
    click: { mockup: 'body', ours: '[aria-label="推桿高度"]' },
  },
  {
    name: 'overview-horizontal-fixed-height',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { view: 'all', hr: 80 }),
    ours: () => window.panel.updateSettings({ view: 'overview', heights: { horizontal: 80 } }),
  },
  {
    name: 'meter-separate-vertical',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { fs: 'split', mc: 'lr' }),
    ours: () => window.panel.updateSettings({ faderStyle: 'split', meterChannels: 'split' }),
  },
  {
    name: 'meter-separate-horizontal',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      Object.assign(window.mockup.state, { fs: 'split', mc: 'lr' })
      window.mockup.state.dirs.focus = 'h'
    },
    ours: () =>
      window.panel.updateSettings({
        faderStyle: 'split',
        meterChannels: 'split',
        directions: { single: 'horizontal' },
      }),
  },
  {
    name: 'meter-first-vertical',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { fs: 'slim', mc: 'lr' }),
    ours: () => window.panel.updateSettings({ faderStyle: 'meterFirst', meterChannels: 'split' }),
  },
  {
    name: 'meter-first-horizontal',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.state.fs = 'slim'
      window.mockup.state.dirs.focus = 'h'
    },
    ours: () => window.panel.updateSettings({ faderStyle: 'meterFirst', directions: { single: 'horizontal' } }),
  },
  {
    name: 'meter-separate-overview',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      Object.assign(window.mockup.state, { view: 'all', fs: 'split' })
      window.mockup.state.dirs.all = 'v'
    },
    ours: () =>
      window.panel.updateSettings({ view: 'overview', faderStyle: 'split', directions: { overview: 'vertical' } }),
  },
  {
    name: 'cap-line-no-ticks',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { kn: 'line', tk: false, so: false }),
    ours: () => window.panel.updateSettings({ knob: 'line', ticks: false, soloButton: false }),
  },
  {
    name: 'cap-arrows-horizontal',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.state.kn = 'ptr'
      window.mockup.state.dirs.focus = 'h'
    },
    ours: () => window.panel.updateSettings({ knob: 'arrows', directions: { single: 'horizontal' } }),
  },
  {
    name: 'cap-arrows-vertical',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => (window.mockup.state.kn = 'ptr'),
    ours: () => window.panel.updateSettings({ knob: 'arrows' }),
  },
  {
    name: 'title-icon-and-text',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { tm: 'both', tmU: true }),
    ours: () => window.panel.updateSettings({ title: 'both' }),
  },
  {
    name: 'title-icon-overview',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { tm: 'icon', tmU: true, view: 'all' }),
    ours: () => window.panel.updateSettings({ title: 'icon', view: 'overview' }),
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
      window.mockup.state.fx = 'lite'
      window.mockup.state.dirs.focus = 'h'
    },
    ours: () => window.panel.updateSettings({ effects: 'subtle', directions: { single: 'horizontal' } }),
  },
  {
    name: 'overload-off',
    width: 900,
    height: 700,
    levels: OVERLOAD,
    mockup: () => (window.mockup.state.fx = 'off'),
    ours: () => window.panel.updateSettings({ effects: 'off' }),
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
      window.panel.updateSettings({ padsOpen: false })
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
      window.mockup.state.view = 'all'
    },
    ours: () => {
      window.fakeCore.setWindows(true)
      window.panel.updateSettings({ view: 'overview' })
    },
  },
  {
    name: 'engine-info-status-bar',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => (window.mockup.state.hz = 'foot'),
    ours: () => window.panel.updateSettings({ engineInfo: 'statusBar' }),
  },
  {
    name: 'engine-info-group',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { hz: 'group', view: 'all' }),
    ours: () => window.panel.updateSettings({ engineInfo: 'group', view: 'overview' }),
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
    name: 'settings-appearance',
    width: 900,
    height: 1040,
    levels: LEVELS,
    mockup: () => {
      Object.assign(window.mockup.state, { page: 'settings', tab: 'look' })
      // 「輸出位置」由輸出清單提供，合併後再一起比對
      document.head.append(Object.assign(document.createElement('style'), { textContent: 'h3:has(+ .npl), .npl { display: none }' }))
    },
    ours: async () => {
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=appearance]')!.click()
    },
  },
  {
    name: 'settings-appearance-narrow',
    width: 400,
    height: 640,
    levels: LEVELS,
    mockup: () => {
      Object.assign(window.mockup.state, { page: 'settings', tab: 'look' })
      // 「輸出位置」由輸出清單提供，合併後再一起比對
      document.head.append(Object.assign(document.createElement('style'), { textContent: 'h3:has(+ .npl), .npl { display: none }' }))
    },
    ours: async () => {
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=appearance]')!.click()
    },
  },
  {
    name: 'settings-general',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { page: 'settings', tab: 'gen', boot: false }),
    ours: async () => {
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
    mockup: () => Object.assign(window.mockup.state, { page: 'settings', tab: 'gen', boot: false }),
    ours: async () => {
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=general]')!.click()
    },
  },
  {
    name: 'settings-operation',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { page: 'settings', tab: 'opst' }),
    ours: async () => {
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=operation]')!.click()
    },
  },
  {
    name: 'settings-operation-narrow',
    width: 400,
    height: 640,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { page: 'settings', tab: 'opst' }),
    ours: async () => {
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=operation]')!.click()
    },
  },
  {
    name: 'accent-align-right',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { acc: '#a78bfa', sal: 'right' }),
    ours: () => window.panel.updateSettings({ accent: '#a78bfa', align: 'right' }),
  },
]
