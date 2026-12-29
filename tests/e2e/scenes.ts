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

/** 選擇列與分頁上的其他輸出也要有音量。 */
const MANY: StillLevels = { ...LEVELS, m2: [-26, -29], ws: [-13, -15], ws2: [-31, -28], ws4: [-40, -44] }

const many = {
  mockup: () => window.mockup.addManyOutputs(),
  ours: () => {
    window.fakeCore.addManyOutputs()
    window.panel.selectGroup('dac')
  },
}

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
    name: 'overview-horizontal-pack',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { view: 'all', lay: 'pack' }),
    ours: () => window.panel.updateSettings({ view: 'overview', layout: 'soundfader.layouts/pack' }),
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
    name: 'overview-vertical-pack',
    width: 760,
    height: 900,
    levels: LEVELS,
    mockup: () => {
      Object.assign(window.mockup.state, { view: 'all', lay: 'pack' })
      window.mockup.state.dirs.all = 'v'
    },
    ours: () => window.panel.updateSettings({ view: 'overview', layout: 'soundfader.layouts/pack', directions: { overview: 'vertical' } }),
  },
  {
    name: 'overview-vertical-fixed-height',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      Object.assign(window.mockup.state, { view: 'all', hv: 300 })
      window.mockup.state.dirs.all = 'v'
    },
    ours: () =>
      window.panel.updateSettings({ view: 'overview', directions: { overview: 'vertical' }, heights: { vertical: 300 } }),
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
    name: 'fold-horizontal',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      window.mockup.syncWindows(true)
      const { state } = window.mockup
      state.view = 'all'
      for (const output of state.outs) output.fold = ['dac', 'phone'].includes(output.id)
    },
    ours: () => {
      window.fakeCore.setWindows(true)
      window.panel.updateSettings({ view: 'overview' })
      window.panel.setFolded(['dac', 'phone'], true)
    },
  },
  {
    // 裡面有推桿過載與獨奏
    name: 'fold-vertical-solo-overload',
    width: 1180,
    height: 800,
    levels: { ...LEVELS, f2: [2, 1], f6: [3, 3] },
    mockup: () => {
      const { state } = window.mockup
      state.view = 'all'
      state.dirs.all = 'v'
      for (const output of state.outs) output.fold = output.id !== 'vmic'
      state.fad[1].solo = true
    },
    ours: () => {
      window.panel.updateSettings({ view: 'overview', directions: { overview: 'vertical' } })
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
      state.view = 'all'
      state.dirs.all = 'v'
      for (const output of state.outs) output.fold = true
    },
    ours: () => {
      window.panel.updateSettings({ view: 'overview', directions: { overview: 'vertical' } })
      window.panel.setFolded(['dac', 'win', 'vmic', 'phone'], true)
    },
  },
  {
    name: 'fold-horizontal-side',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => {
      const { state } = window.mockup
      Object.assign(state, { view: 'all', lay: 'side' })
      for (const output of state.outs) output.fold = ['dac', 'vmic'].includes(output.id)
    },
    ours: () => {
      window.panel.updateSettings({ view: 'overview', layout: 'soundfader.layouts/side' })
      window.panel.setFolded(['dac', 'vmic'], true)
    },
  },
  {
    // 側欄的折疊群組固定是橫向的一行，和旁邊的直向推桿同時出現
    name: 'fold-vertical-side',
    width: 1180,
    height: 800,
    levels: MANY,
    // 同時有直向與橫向的音量表，邊緣的平滑差異比平常多
    allowedPixels: 230,
    mockup: () => {
      window.mockup.addManyOutputs()
      const { state } = window.mockup
      Object.assign(state, { view: 'all', lay: 'side' })
      state.dirs.all = 'v'
      for (const output of state.outs) output.fold = !['dac', 'win', 'ws'].includes(output.id)
    },
    ours: () => {
      window.fakeCore.addManyOutputs()
      window.panel.updateSettings({ view: 'overview', layout: 'soundfader.layouts/side', directions: { overview: 'vertical' } })
      const shown = ['dac', 'win', 'ws']
      window.panel.setFolded(window.panel.groups.map(({ id }) => id).filter((id) => !shown.includes(id)), true)
    },
  },
  {
    // 視窗太窄時，側欄改放在上面
    name: 'fold-side-narrow',
    width: 540,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      const { state } = window.mockup
      Object.assign(state, { view: 'all', lay: 'side' })
      for (const output of state.outs) output.fold = output.id !== 'win'
    },
    ours: () => {
      window.panel.updateSettings({ view: 'overview', layout: 'soundfader.layouts/side' })
      window.panel.setFolded(['dac', 'vmic', 'phone'], true)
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
      Object.assign(state, { view: 'all', edit: true })
      state.dirs.all = 'v'
    },
    ours: () => {
      window.panel.updateSettings({ view: 'overview', directions: { overview: 'vertical' } })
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
      state.view = 'all'
      for (const output of state.outs) output.fold = output.id !== 'win'
    },
    ours: () => {
      window.panel.updateSettings({ view: 'overview' })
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
      state.view = 'all'
      for (const output of state.outs) output.fold = output.id !== 'dac'
    },
    ours: () => {
      window.panel.updateSettings({ view: 'overview' })
      window.panel.setFolded(['win', 'vmic', 'phone'], true)
    },
    click: { mockup: '.card:has([data-list=dac]) h3', ours: '[data-group=dac] h3', button: 'right' },
  },
  {
    name: 'meter-separate-vertical',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { fs: 'split', mc: 'lr' }),
    ours: () => window.useStyle('beside', { channels: 'split' }),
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
    ours: () => {
      window.useStyle('beside', { channels: 'split' })
      window.panel.updateSettings({ directions: { single: 'horizontal' } })
    },
  },
  {
    name: 'meter-first-vertical',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { fs: 'slim', mc: 'lr' }),
    ours: () => window.useStyle('meter', { channels: 'split' }),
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
    ours: () => {
      window.useStyle('meter')
      window.panel.updateSettings({ directions: { single: 'horizontal' } })
    },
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
    ours: () => {
      window.useStyle('beside')
      window.panel.updateSettings({ view: 'overview', directions: { overview: 'vertical' } })
    },
  },
  {
    name: 'cap-line-no-ticks',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { kn: 'line', tk: false, so: false }),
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
      window.mockup.state.kn = 'ptr'
      window.mockup.state.dirs.focus = 'h'
    },
    ours: () => {
      window.useStyle('inside', { cap: 'arrows' })
      window.panel.updateSettings({ directions: { single: 'horizontal' } })
    },
  },
  {
    name: 'cap-arrows-vertical',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => (window.mockup.state.kn = 'ptr'),
    ours: () => window.useStyle('inside', { cap: 'arrows' }),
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
    ours: () => {
      window.useStyle('inside', { effects: 'subtle' })
      window.panel.updateSettings({ directions: { single: 'horizontal' } })
    },
  },
  {
    name: 'overload-off',
    width: 900,
    height: 700,
    levels: OVERLOAD,
    mockup: () => (window.mockup.state.fx = 'off'),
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
    ours: () => window.panel.updateSettings({ summaries: { matrix: 'lamp' } }),
  },
  {
    name: 'engine-info-group',
    width: 1180,
    height: 800,
    levels: LEVELS,
    mockup: () => Object.assign(window.mockup.state, { hz: 'group', view: 'all' }),
    ours: () => window.panel.updateSettings({ summaries: { matrix: 'group' }, view: 'overview' }),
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
      window.mockup.syncWindows(true)
      Object.assign(window.mockup.state, { page: 'settings', tab: 'look' })
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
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
      window.mockup.syncWindows(true)
      Object.assign(window.mockup.state, { page: 'settings', tab: 'look' })
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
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
    mockup: () => {
      window.mockup.syncWindows(true)
      Object.assign(window.mockup.state, { page: 'settings', tab: 'gen', boot: false })
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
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
    mockup: () => {
      window.mockup.syncWindows(true)
      Object.assign(window.mockup.state, { page: 'settings', tab: 'gen', boot: false })
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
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
    mockup: () => {
      window.mockup.syncWindows(true)
      Object.assign(window.mockup.state, { page: 'settings', tab: 'opst' })
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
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
    mockup: () => {
      window.mockup.syncWindows(true)
      Object.assign(window.mockup.state, { page: 'settings', tab: 'opst' })
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
      document.querySelector<HTMLElement>('footer [aria-label="設定"]')!.click()
      await Promise.resolve()
      document.querySelector<HTMLElement>('[data-page=operation]')!.click()
    },
  },
  {
    // 兩邊隱藏的程式不同，所以都改成沒有隱藏
    name: 'settings-plugin',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.syncWindows(true)
      for (const fader of window.mockup.state.fad) fader.hid = false
      Object.assign(window.mockup.state, { page: 'settings', tab: 'p_ws' })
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
    mockup: () => {
      window.mockup.syncWindows(true)
      Object.assign(window.mockup.state, { page: 'settings', tab: 'ai' })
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
    mockup: () => Object.assign(window.mockup.state, { acc: '#a78bfa', sal: 'right' }),
    ours: () => window.panel.updateSettings({ accent: '#a78bfa', align: 'right' }),
  },
  { name: 'outputs-list', width: 1180, height: 800, levels: MANY, ...many },
  {
    name: 'outputs-list-right-icons-only',
    width: 960,
    height: 700,
    levels: MANY,
    mockup: () => {
      window.mockup.addManyOutputs()
      Object.assign(window.mockup.state, { pos: 'right', lw: 64 })
    },
    ours: () => {
      window.fakeCore.addManyOutputs()
      window.panel.selectGroup('dac')
      window.panel.updateSettings({ outputPosition: 'right', outputListWidth: 64 })
    },
  },
  { name: 'outputs-picker', width: 620, height: 520, levels: MANY, ...many },
  { name: 'outputs-picker-smallest', width: 400, height: 520, levels: MANY, ...many },
  {
    name: 'outputs-picker-open',
    width: 620,
    height: 520,
    levels: MANY,
    ...many,
    click: { mockup: '.pc', ours: '[data-opens=outputs]' },
    // 清單的陰影蓋到畫面切換按鈕，圖示的位置差異有 224 個像素
    allowedPixels: 250,
  },
  {
    // 目前的輸出沒有過載，其他輸出過載時顯示紅點
    name: 'outputs-picker-other-overload',
    width: 620,
    height: 520,
    levels: { ...MANY, f5: [2, 1] },
    ...many,
  },
  {
    // Windows 的輸出多一行選項，最小的視窗仍不用捲動
    name: 'outputs-picker-windows',
    width: 620,
    height: 520,
    levels: MANY,
    mockup: () => {
      window.mockup.addManyOutputs()
      window.mockup.state.out = 'ws'
    },
    ours: () => {
      window.fakeCore.addManyOutputs()
      window.panel.selectGroup('ws')
    },
  },
  {
    name: 'outputs-tabs',
    width: 900,
    height: 700,
    levels: MANY,
    mockup: () => {
      window.mockup.addManyOutputs()
      window.mockup.state.pos = 'top'
    },
    ours: () => {
      window.fakeCore.addManyOutputs()
      window.panel.selectGroup('dac')
      window.panel.updateSettings({ outputPosition: 'top' })
    },
  },
  {
    // 模擬頁的分頁只看各輸出自己的標題設定，所以逐一設定；推桿也跟著設定
    name: 'outputs-tabs-icon-and-text',
    width: 1180,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      const { state } = window.mockup
      Object.assign(state, { pos: 'top', tm: 'both', tmU: true })
      for (const output of state.outs) output.tm = 'both'
    },
    ours: () => window.panel.updateSettings({ outputPosition: 'top', title: 'both' }),
  },
  {
    name: 'outputs-position',
    width: 620,
    height: 520,
    levels: LEVELS,
    mockup: nothing,
    ours: nothing,
    click: { mockup: '[data-np]', ours: '[data-opens=position]' },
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
      window.mockup.state.dirs.focus = 'h'
      window.mockup.actions.tour()
      window.mockup.render()
    },
    ours: async () => {
      window.panel.updateSettings({ directions: { single: 'horizontal' } })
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
    name: 'tour-apps',
    width: 900,
    height: 700,
    levels: LEVELS,
    mockup: () => {
      window.mockup.syncWindows(true)
      window.mockup.actions.tour()
      window.mockup.render()
      for (let step = 0; step < 1; step++) {
        window.mockup.actions.tnext()
        window.mockup.render()
      }
    },
    ours: async () => {
      window.fakeCore.setWindows(true)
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
    name: 'tour-view',
    width: 400,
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
    name: 'tour-edit',
    width: 900,
    height: 700,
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
    name: 'tour-settings',
    width: 400,
    height: 520,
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
]
