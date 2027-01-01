/** 假的核心：照控制接口回應，規則只做到能讓畫面走到每種狀態。 */
import { systemLocale, type Locale } from '../../i18n/index.svelte.ts'
import { arrange, rearrange } from '../../layout/order.ts'
import { DEFAULT_MAX_DB } from '../../layout/fader.ts'
import { isFree } from '../../layout/pads.ts'
import { fadersOf } from '../pad-rules.ts'
import type { ScreenName } from '../screens.ts'
import {
  ApiError,
  changeBackground,
  OPTION_FIELDS,
  EDITS,
  MODULES,
  type Ability,
  type Changed,
  type Connection,
  type ConnectionHandlers,
  type Db,
  type ErrorCode,
  type Fader,
  type Fn,
  type Group,
  type Item,
  type Message,
  type MeterTable,
  type Method,
  type Pad,
  type Params,
  type Plugin,
  type Pressed,
  type Result,
  type Say,
  type Settings,
  type SettingValue,
  type ShortcutReach,
  type Snapshot,
  type Update,
  type LookChange,
} from '../api.ts'
import {
  DEFAULT_REMEMBERED,
  DEFAULT_SETTINGS,
  SOURCES,
  STYLES,
  UNROUTED,
  createOption,
  DEVICE_NAMES,
  TWELVE_OUTPUTS,
  LAYOUTS,
  defaultPads,
  externalPage,
  extraFormats,
  formatCommands,
  pluginIcon,
  extraSections,
  fader as createFader,
  FEATURES,
  matrixPage,
  matrixSection,
  matrixSources,
  licenseMark,
  meetingPad,
  NO_MODULE,
  NO_PAGE,
  pad as createPad,
  padText,
  plugin,
  pluginTexts,
  say,
  surround,
  talkPad,
  windowsOptions,
  windowsPage,
  windowsSection,
  type Declared,
  SOFTWARE_MAX,
  type PluginId,
  type SourceId,
} from './data.ts'
import { Runner, type Goal, type Plan } from './functions.ts'
import { FakeLevels } from './levels.ts'
import { Steps } from './steps.ts'
import { switchOptions } from './switching.ts'

/** 選排法或樣式的設定，以及各自的選項存在哪裡。 */
const CHOICES = [
  ['layout', 'layoutOptions', 'layouts'],
  ['style', 'styleOptions', 'styles'],
  ['flyout', 'flyoutOptions', 'layouts'],
  ['flyoutStyle', 'flyoutStyleOptions', 'styles'],
] as const

const FRAME_MS = 33
const CONFIRM_MS = 3000
const RESTART_MS = 1800
const MOVE_MS = 900
const LICENSE_MS = 300
const HOT_BOOST = 20

const COLLECTIONS = ['plugins', 'groups', 'faders', 'pads', 'options', 'switches', 'commands', 'messages'] as const
/** 裝置用自己的曲線回報百分比，和程式的振幅不同；-10 dB 大約是 50%。 */
const DEVICE_CURVE = 34

/** 插件標示用來決定主要輸出的選項。 */
const MAIN_OPTION = 'windows/default'
const WHOLES = ['groupOrder', 'main', 'layoutShared', 'flyout', 'sources', 'settings', 'remembered', 'access', 'update', 'undoSteps', 'features'] as const

/** 一個畫面自己的那一份。 */
const on = <T extends { flyout: object }>(item: T, screen: ScreenName | undefined): T['flyout'] => (screen === 'flyout' ? item.flyout : item)

type Handlers = { [M in Method]: (params: Params<M>) => Result<M> }
/** 功能或按鈕 → 快捷鍵；`keys` 是 null 時是清除了。 */
type SavedShortcuts = Record<string, { keys: string | null; global: boolean }>

/** 每支推桿各聲道的電平 (dBFS)。 */
export type StillLevels = Record<string, readonly number[]>

export interface Scenario {
  offline: boolean
  windows: boolean
  unplugged: boolean
  hot: boolean
  limited: boolean
  padFails: boolean
}

type NewMessage = Pick<Message, 'kind' | 'level' | 'title'> & Partial<Message>

export class FakeCore implements Connection {
  #state: Snapshot
  /** 上一次送出的內容，用來找出有變的部分。 */
  #sent: Snapshot
  #handlers: ConnectionHandlers | null = null
  #levels = new FakeLevels()
  /** 固定的電平；null 時持續變動。截圖比對用。 */
  #still: StillLevels | null = null
  #meterColumns: MeterTable['columns'] = []
  #meterVersion = 0
  /** 每顆按鈕的功能進行到哪裡；內容改變時重新建立。 */
  #runners = new Map<string, Runner>()
  /** 選資料夾視窗的答案：插件名稱、取消，或不能加入的原因。 */
  chosenPlugin: string | null | ErrorCode = null
  /** 選到的插件有哪些能力。 */
  chosenAbilities: Ability[] = ['device']
  /** 選檔視窗的答案：檔名、取消，或打不開。 */
  chosenImage: string | null | Error = null
  /** 匯出診斷資料的結果；false 是取消。 */
  exported: boolean | Error = true
  /** 使用者改過的插件設定。 */
  #configured: Record<string, Record<string, SettingValue>> = {}
  #windowsSummary: Plugin['summary'] = null
  /** 開啟過的插件視窗。 */
  readonly openedWindows: string[] = []
  /** 沒有授權的虛擬音效格式。 */
  readonly unlicensed = new Set<string>()
  /** 插件連線中，但還不能用的選項。 */
  readonly unready = new Set<string>()
  /** 不照著移動推桿的選項。 */
  readonly refusing = new Set<string>()
  /** 執行過的指令。 */
  readonly commands: string[] = []
  /** 開啟過幾次下載頁。 */
  openedDownloads = 0
  /** 畫面回報過的操作，內容是當時忙不忙。 */
  readonly activity: boolean[] = []
  #armed: string | null = null
  #armTimer: ReturnType<typeof setTimeout> | undefined
  #nextId = 1
  /** 群組與推桿原本的順序，不受隱藏與鎖定影響。 */
  #groupOrder: string[]
  #order = new Map<string, string[]>()
  /** 正在編輯版面時的步驟。 */
  #steps = new Steps<ReturnType<FakeCore['layout']>>()
  /** 只有編輯版面時的修改算步驟，也只有這時才能復原。 */
  #isEditing = false
  /** 使用者改過的快捷鍵。 */
  #shortcuts: SavedShortcuts = {}
  /** 其他程式已經使用的按鍵。 */
  readonly takenKeys = new Set<string>()
  /** 要求顯示或隱藏視窗的次數。 */
  windowToggles = 0
  /** 畫面說正在指定新的快捷鍵。 */
  isRecording = false
  /** 刪除的推桿與按鈕，復原時放回去。 */
  #removed = new Map<string, Fader | Pad>()
  /** 可以復原的刪除。 */
  #undo = new Map<string, () => void>()
  #systemLocale: Locale
  readonly scenario: Scenario = {
    offline: false,
    windows: false,
    unplugged: false,
    hot: false,
    limited: false,
    padFails: false,
  }

  constructor(languages: readonly string[], settings: Partial<Settings> = {}) {
    this.#systemLocale = systemLocale(languages)
    const { groups, faders } = matrixSection()
    this.#groupOrder = groups.map((group) => group.id)
    for (const group of groups) this.#order.set(group.id, group.faders)
    const byId = <T extends { id: string }>(items: T[]) => Object.fromEntries(items.map((item) => [item.id, item]))
    this.#state = {
      rev: 1,
      ticks: 0,
      plugins: byId([plugin('matrix'), plugin(LAYOUTS), plugin(STYLES)]),
      groups: byId(groups),
      faders: byId(faders),
      pads: byId(defaultPads(this.#systemLocale)),
      options: {},
      switches: {},
      commands: {
        'matrix/restart': {
          id: 'matrix/restart',
          plugin: 'matrix',
          name: say('matrix', 'restart'),
          risky: true,
          assignable: true,
          hold: false,
          enabled: true,
        },
      },
      messages: {},
      groupOrder: groups.map((group) => group.id),
      main: null,
      layoutShared: {},
      flyout: { groupOrder: groups.map((group) => group.id), main: null, layoutShared: {} },
      sources: matrixSources(),
      settings: { ...structuredClone(DEFAULT_SETTINGS), ...settings },
      remembered: structuredClone(DEFAULT_REMEMBERED),
      access: { ai: 'off' },
      update: {
        ...{ current: '0.1.0', canInstall: true, state: 'idle' },
        ...{ version: null, beta: false, notes: null, percent: null, problem: null },
      },
      undoSteps: 0,
      features: [],
    }
    this.#derive()
    this.#sent = structuredClone(this.#state)
  }

  flush = async () => {}

  listen(handlers: ConnectionHandlers): () => void {
    this.#handlers = handlers
    const timer = setInterval(() => {
      this.#levels.step()
      this.#sendMeters()
    }, FRAME_MS)
    return () => {
      clearInterval(timer)
      this.#handlers = null
    }
  }

  async request<M extends Method>(method: M, params: Params<M>): Promise<Result<M>> {
    const handler = this.#methods[method] as (params: Params<M>) => Result<M>
    const before = this.#isEditing && EDITS.has(method) && !('screen' in params && params.screen === 'flyout') ? this.layout() : null
    let result = handler(params)
    if (before) {
      const undo = this.#steps.add(before, this.layout(), () => `u${this.#nextId++}`)
      if ('undo' in result) result = { ...result, undo }
    }
    this.#commit()
    return structuredClone(result)
  }

  /** 固定電平；傳 null 恢復變動。 */
  holdLevels(levels: StillLevels | null) {
    this.#still = levels
    this.#sendMeters()
  }

  // ---- 逐步復原 ----

  /** 可以復原的內容；沒有音量、靜音與獨奏。 */
  layout() {
    const { groups, faders, pads, options, layoutShared, settings } = this.#state
    const each = <T, R>(items: Record<string, T>, pick: (item: T) => R) =>
      Object.fromEntries(Object.entries(items).map(([id, item]) => [id, pick(item)]))
    const { layout, layoutOptions, style, styleOptions } = settings
    return structuredClone({
      groupOrder: this.#groupOrder,
      order: Object.fromEntries(this.#order),
      groups: each(groups, ({ name, hidden, folded, layoutData }) => ({ name, hidden, folded, layoutData })),
      faders: each(
        faders,
        ({ name, defaultNames, color, icon, title, style, ownLook, hidden, slot, source, channels, maxDb }) =>
          ({ name, defaultNames, color, icon, title, style, ownLook, hidden, slot, source, channels, maxDb }),
      ),
      pads: each(pads, ({ x, y, w, h, text, style, function: fn }) => ({ x, y, w, h, text, style, function: fn })),
      hiddenItems: each(options, ({ items }) => Object.fromEntries(items.map(({ id, listed }) => [id, listed]))),
      layoutShared,
      shortcuts: this.#shortcuts,
      settings: { layout, layoutOptions, style, styleOptions },
    })
  }

  #restore = (next: ReturnType<FakeCore['layout']>) => {
    const { groups, options, settings } = this.#state
    const places = Object.entries(next.pads).map(([id, pad]) => ({ ...pad, id }))
    const taken = places.find((pad) => !isFree(pad, places, 4, [pad.id]))
    if (taken) throw new ApiError('conflict', taken.id)
    const put = <T extends Fader | Pad>(items: Record<string, T>, wanted: Record<string, Partial<T>>) => {
      for (const id in items) {
        if (id in wanted) continue
        this.#removed.set(id, items[id])
        delete items[id]
      }
      for (const id in wanted) items[id] = { ...(items[id] ?? this.#removed.get(id)), ...wanted[id] }
    }
    put(this.#state.faders, next.faders)
    put(this.#state.pads, next.pads)
    for (const id in next.groups) if (id in groups) Object.assign(groups[id], next.groups[id])
    for (const id in next.hiddenItems) {
      for (const item of options[id]?.items ?? []) item.listed = next.hiddenItems[id][item.id] ?? item.listed
    }
    this.#groupOrder = next.groupOrder
    this.#order = new Map(Object.entries(next.order))
    this.#state.layoutShared = next.layoutShared
    Object.assign(settings, next.settings)
    this.#returnShortcuts(next.shortcuts)
  }

  // ---- 快捷鍵 ----

  /** 可以有快捷鍵的功能與按鈕。 */
  get #shortcutUsers() {
    return [...FEATURES.map(({ id }) => id), ...Object.keys(this.#state.pads)]
  }

  #keysOf(id: string, saved = this.#shortcuts): string | null {
    return id in saved ? saved[id].keys : (FEATURES.find((one) => one.id === id)?.default ?? null)
  }

  #isGlobal = (id: string) => this.#shortcuts[id]?.global === true

  /** 為什麼不能在其他程式中也有效。 */
  #blockedOf(id: string, keys: string): ShortcutReach['blocked'] {
    const pad = this.#state.pads[id]
    if (pad?.needs.person) return 'confirm'
    if (pad?.needs.menu) return 'menu'
    const isReserved = /^(Ctrl|Alt|Win)\+|\+Win\+|^(Shift\+)?(F1[3-9]|F2\d|Media\w+|Audio\w+)$/.test(keys)
    return FEATURES.find((one) => one.id === id)?.blocked ?? (isReserved ? null : 'typing')
  }

  #reachOf(id: string): ShortcutReach {
    const [keys, global] = [this.#keysOf(id), this.#isGlobal(id)]
    const blocked = keys === null ? null : this.#blockedOf(id, keys)
    return { global, blocked, problem: global && !blocked && keys && this.takenKeys.has(keys) ? 'taken' : null }
  }

  /** 在其他程式中按了快捷鍵；`opens` 是主程式同時叫出了視窗。 */
  pressElsewhere(id: string, opens: boolean) {
    this.#handlers?.shortcut({ id, opens })
  }

  /** 快捷鍵改變後，按住的按鈕要放開。 */
  #letGo(id: string) {
    this.#runners.get(id)?.release()
  }

  /** 換成復原後的快捷鍵；按鍵已經有別的用途的留空並說明。 */
  #returnShortcuts(next: SavedShortcuts) {
    const before = this.#shortcuts
    this.#shortcuts = { ...next }
    const users = this.#shortcutUsers
    const lost = users.filter((id) => {
      const keys = this.#keysOf(id)
      if (keys === this.#keysOf(id, before)) return false
      this.#letGo(id)
      if (keys === null || !users.some((other) => other !== id && this.#keysOf(other) === keys)) return false
      this.#shortcuts[id] = { keys: null, global: false }
      return true
    })
    if (lost.length === 0) return
    this.#post({
      kind: 'shortcut.lost',
      level: 'info',
      title: { key: 'shortcut.lost' },
      body: { key: 'shortcut.lost.body' },
      items: lost.map((id) => {
        const pad = this.#state.pads[id]
        const title = pad ? pad.text : FEATURES.find((one) => one.id === id)!.name
        return { title, body: [], target: pad ? { type: 'pad', id } : null }
      }),
      attention: true,
    })
  }

  // ---- 狀態 ----

  /** 算出由其他欄位決定的內容。 */
  #derive() {
    this.#state.ticks = this.#now()
    const { groups, faders, pads, plugins, commands } = this.#state
    const hiddenLast = (ids: string[], items: Record<string, Group | Fader>, screen: ScreenName) => {
      const isHidden = (id: string) => on(items[id], screen).hidden
      return [...ids.filter((id) => !isHidden(id)), ...ids.filter(isHidden)]
    }
    this.#state.undoSteps = this.#steps.count
    for (const { value, items } of Object.values(this.#state.options)) {
      for (const item of items) item.hidden = !item.listed && item.id !== value
    }
    // 停用的插件不列在畫面上
    const enabled = this.#groupOrder.filter((id) => plugins[groups[id].plugin].enabled)
    const device = this.#state.options[MAIN_OPTION]?.value ?? ''
    for (const screen of ['main', 'flyout'] as const) {
      const seen = on(this.#state, screen)
      seen.groupOrder = hiddenLast(enabled, groups, screen)
      const usable = enabled.filter((id) => !on(groups[id], screen).hidden && faders[id]?.master)
      seen.main = usable.includes(device) ? { group: device, option: MAIN_OPTION } : usable.length > 0 ? { group: usable[0], option: null } : null
      for (const group of Object.values(groups)) {
        const order = hiddenLast(this.#order.get(group.id)!, faders, screen)
        const shown = order.filter((id) => !on(faders[id], screen).hidden).map((id) => ({ id, lockedSlot: faders[id].slot }))
        on(group, screen).faders = [...arrange(shown).map(({ id }) => id), ...order.slice(shown.length)]
      }
    }
    for (const group of Object.values(groups)) {
      group.online = plugins[group.plugin].state === 'connected'
      const members = group.faders.map((id) => faders[id])
      const soloing = members.some((fader) => fader.solo)
      for (const fader of members) {
        if (group.plugin === 'windows') {
          const percent = typeof fader.db === 'number' ? Math.round(10 ** (fader.db / (fader.master ? DEVICE_CURVE : 20)) * 100) : 0
          fader.display = say('windows', 'percent', { percent: `${percent}` })
        }
        fader.enabled = group.online && ['active', 'idle'].includes(fader.availability)
        fader.silent =
          fader.mute === true || (!fader.master && (faders[group.id].mute === true || (soloing && !fader.solo)))
        const software = group.plugin === 'windows' || this.scenario.limited ? 0 : SOFTWARE_MAX[group.plugin as PluginId]
        fader.range = { min: '-inf', max: Math.min(software, fader.maxDb ?? DEFAULT_MAX_DB), software }
      }
    }
    for (const plugin of Object.values(plugins)) Object.assign(plugin, this.#pageOf(plugin))
    for (const option of Object.values(this.#state.options)) option.enabled = plugins[option.plugin].state === 'connected' && !this.unready.has(option.id)
    for (const command of Object.values(commands)) command.enabled = plugins[command.plugin].state === 'connected'
    for (const pad of Object.values(pads)) {
      Object.assign(pad, this.#runnerOf(pad).state, { armed: this.#armedAt(pad.id) })
      if (this.scenario.padFails && pad.id === 'micall') Object.assign(pad, { lamp: 'half', mutes: true })
    }
    for (const pad of Object.values(pads)) {
      const keys = this.#keysOf(pad.id)
      pad.shortcut = keys === null ? null : { keys, ...this.#reachOf(pad.id) }
    }
    this.#state.features = FEATURES.map((one) => ({ ...one, keys: this.#keysOf(one.id), ...this.#reachOf(one.id) }))
  }

  /** 設定頁的內容；插件沒有執行時是空的。 */
  #pageOf({ id, state }: Plugin) {
    if (!['connected', 'offline', 'restarting'].includes(state)) return NO_PAGE
    const { groups, options } = this.#state
    const nameOf = (group: string | null | undefined) => {
      const found = group ? groups[group] : undefined
      return found ? (found.name ?? (found.defaultName as string)) : '—'
    }
    const values = this.#configured[id] ?? {}
    if (id === 'external') return this.#state.plugins[id].provides.includes('device') ? externalPage(values) : NO_PAGE
    if (id === 'windows') {
      const device = (option: string) => nameOf(options[`windows/${option}`]?.value)
      return { ...windowsPage(device('default'), device('communications'), values), summary: this.#windowsSummary }
    }
    const outputs = this.#groupOrder.filter((group) => groups[group].plugin === id)
    const slots: Record<string, string> = { dac: 'ASIO32 · Topping USB Audio Device', win: 'WIN1', vmic: 'VAIO1', phone: 'VBAN1' }
    return matrixPage(
      state === 'connected',
      values,
      outputs.map((group) => ({
        name: nameOf(group),
        slot: slots[group] ?? 'ASIO64B',
        running: groups[group].availability !== 'absent',
      })),
    )
  }

  /** 把有變的部分送給畫面。 */
  #commit() {
    this.#derive()
    const state: Changed['state'] = {}
    const changes = state as Record<string, unknown>
    const differs = (a: unknown, b: unknown) => JSON.stringify(a) !== JSON.stringify(b)
    for (const name of COLLECTIONS) {
      const [now, before]: Record<string, unknown>[] = [this.#state[name], this.#sent[name]]
      const changed: Record<string, unknown> = {}
      for (const id in now) if (differs(now[id], before[id])) changed[id] = now[id]
      for (const id in before) if (!(id in now)) changed[id] = null
      if (Object.keys(changed).length > 0) changes[name] = changed
    }
    for (const name of WHOLES) if (differs(this.#state[name], this.#sent[name])) changes[name] = this.#state[name]
    if (Object.keys(changes).length === 0) return
    this.#state.rev++
    this.#sent = structuredClone(this.#state)
    this.#handlers?.changed(structuredClone({ rev: this.#state.rev, ticks: this.#now(), state }))
  }

  #later(ms: number, run: () => void) {
    return setTimeout(() => {
      run()
      this.#commit()
    }, ms)
  }

  #sendMeters() {
    if (!this.#handlers || this.#meterColumns.length === 0) return
    const levels = this.#still ? null : this.#levels.read(this.#state, this.scenario.hot ? HOT_BOOST : 0)
    const view = new DataView(new ArrayBuffer(4 + this.#meterColumns.length * 4))
    view.setUint32(0, this.#meterVersion, true)
    this.#meterColumns.forEach(({ id, channel }, index) => {
      const level = (this.#still ? this.#still[id] : levels?.get(id))?.[channel] ?? -Infinity
      view.setFloat32(4 + index * 4, level, true)
    })
    this.#handlers.meters(view.buffer)
  }

  #fader(id: string): Fader {
    const fader = this.#state.faders[id]
    if (!fader) throw new ApiError('notFound', id)
    if (!fader.enabled) throw new ApiError('offline', id)
    return fader
  }

  #pad(id: string): Pad {
    const pad = this.#state.pads[id]
    if (!pad) throw new ApiError('notFound', id)
    if (!pad.enabled) throw new ApiError('offline', id)
    return pad
  }

  // ---- 按鈕 ----

  /** 和畫面的時鐘不同，才看得出有沒有換算。 */
  #now = () => performance.now() + 1_000_000

  /** 算出每一項的目標值，後面的蓋過前面的。 */
  #plan = (items: readonly Item[]): Plan => {
    const plan: Plan = new Map()
    const at = (id: string) => {
      const goal = plan.get(id) ?? {}
      plan.set(id, goal)
      return goal
    }
    for (const item of items) {
      if ('option' in item) at(item.option).item = item.item
      else if ('switch' in item) at(item.switch).on = item.on
      else {
        for (const { id, db, range } of fadersOf(item, this.#state.faders)) {
          const goal = at(id)
          if (item.mute !== undefined) goal.mute = item.mute
          if (item.db !== undefined) goal.db = item.db
          const from = goal.db ?? db
          if (item.by !== undefined && typeof from === 'number') goal.db = Math.max(-60, Math.min(range!.max as number, from + item.by))
        }
      }
    }
    return plan
  }

  /** 目前的值；不存在或不能操作時是 null。 */
  #current = (id: string): Goal | null => {
    const { faders, options, switches } = this.#state
    if (faders[id]) return faders[id].enabled ? { db: faders[id].db!, mute: faders[id].mute! } : null
    if (options[id]) return options[id].enabled ? { item: options[id].value } : null
    if (switches[id]) return switches[id].enabled ? { on: switches[id].on! } : null
    return null
  }

  #assign = (plan: Plan) => {
    const { faders, options, switches } = this.#state
    for (const [id, { item, on, ...level }] of plan) {
      if (!this.#current(id)) continue
      if (faders[id]) Object.assign(faders[id], level)
      if (on !== undefined) switches[id].on = on
      if (item == null || options[id].value === item) continue
      if (options[id].moves && options[id].targets.length > 0) this.#moveApp(options[id].targets[0], id, item)
      else if (this.unlicensed.has(item)) this.#refuseLicense(id, item)
      else {
        options[id].value = item
        for (const entry of this.#sameItems(id, item)) Object.assign(entry, { state: 'usable', mark: null })
      }
    }
  }

  /** 把每個 `capture` 換成目前的音量、靜音、選項與開關；有風險的不記，讀不到的推桿保留送來的。 */
  #captured = (fn: Fn): Fn => {
    if (fn.type === 'sequence') return { ...fn, steps: fn.steps.map(this.#captured) }
    if (fn.type === 'choose') {
      return { ...fn, choices: fn.choices.map(({ name, function: inside }) => ({ name, function: this.#captured(inside) })) }
    }
    if (fn.type !== 'set' || !fn.capture) return fn
    const { capture: _, ...set } = fn
    const { faders, options, switches } = this.#state
    const unread = set.items.filter((item) => 'faders' in item && item.faders.every((id) => !this.#current(id)))
    const items: Item[] = [
      ...Object.values(faders).filter(({ id }) => this.#current(id)).map(({ id, db, mute }) => ({ faders: [id], db: db!, mute: mute! })),
      ...unread,
      ...Object.values(options)
        .filter(({ id, risky, value }) => !risky && value !== null && this.#current(id))
        .map(({ id, value }) => ({ option: id, item: value! })),
      ...Object.values(switches).filter(({ id, on }) => on !== null && this.#current(id)).map(({ id, on }) => ({ switch: id, on: on! })),
    ]
    return { ...set, items }
  }

  #isMissing = (item: Item): boolean => {
    const { faders, options, switches } = this.#state
    if ('option' in item) return !options[item.option]?.items.some(({ id }) => id === item.item)
    if ('switch' in item) return !(item.switch in switches)
    return 'faders' in item ? item.faders.some((id) => !(id in faders)) : fadersOf(item, faders).length === 0
  }

  #createRunner = (fn: Fn) =>
    new Runner(fn, {
      now: this.#now,
      later: (ms, run) => this.#later(ms, run),
      current: this.#current,
      plan: this.#plan,
      assign: this.#assign,
      isMissing: this.#isMissing,
      isRiskyOption: (id) => this.#state.options[id]?.risky === true,
      command: (id) => this.#state.commands[id],
      run: (id) => {
        this.commands.push(id)
        if (id === 'matrix/restart') this.#restart()
      },
    })

  #runnerOf({ id, function: fn }: Pick<Pad, 'id' | 'function'>): Runner {
    const known = this.#runners.get(id)
    if (known && JSON.stringify(known.fn) === JSON.stringify(fn)) return known
    known?.end()
    const runner = this.#createRunner(fn)
    this.#runners.set(id, runner)
    return runner
  }

  /** 修改或刪除按鈕時，先結束它正在做的事。 */
  #stop(id: string) {
    this.#runners.get(id)?.end()
    this.#runners.delete(id)
  }

  /** 正在等再按一次的是這顆按鈕的哪裡。 */
  #armedAt(id: string): number[] | null {
    const start = `pad\n${id}\n`
    return this.#armed?.startsWith(start) ? (JSON.parse(this.#armed.slice(start.length)) as number[]) : null
  }

  /** 已經按過一次時回傳 true，否則開始等待。 */
  #isConfirmed(key: string): boolean {
    if (this.#armed !== key) {
      this.#arm(key)
      return false
    }
    clearTimeout(this.#armTimer)
    this.#armed = null
    return true
  }

  /** 等待再按一次；時間到就取消。 */
  #arm(id: string) {
    this.#armed = id
    clearTimeout(this.#armTimer)
    this.#armTimer = this.#later(CONFIRM_MS, () => (this.#armed = null))
  }

  #restart() {
    const { matrix } = this.#state.plugins
    matrix.state = 'restarting'
    this.#later(RESTART_MS, () => {
      if (matrix.state === 'restarting') matrix.state = this.scenario.offline ? 'offline' : 'connected'
    })
  }

  // ---- 訊息 ----

  #post(message: NewMessage): string {
    const id = `m${this.#nextId++}`
    for (const old of Object.values(this.#state.messages)) {
      if (old.kind === message.kind && old.outcome === null) delete this.#state.messages[old.id]
    }
    this.#state.messages[id] = {
      id,
      time: Date.now(),
      body: null,
      items: [],
      buttons: [],
      target: null,
      read: false,
      attention: false,
      outcome: null,
      ...message,
    }
    return id
  }

  #withdraw(kind: string) {
    for (const { id, kind: k } of Object.values(this.#state.messages)) if (k === kind) delete this.#state.messages[id]
  }

  #act(message: Message, button: string): Pressed {
    // 提醒的按鈕對應有風險的指令，要再按一次
    if (message.kind === 'plugin.notice') {
      if (!this.#isConfirmed(message.id)) return { status: 'confirm' }
      this.setLimited(false)
      return { status: 'done' }
    }
    if (button === 'install' || button === 'openPage') this.#methods['update.install']({})
    if (button === 'tryViews') this.#tryViews(Object.values(this.#state.plugins))
    if (button === 'addPlugin') this.#methods['plugin.enable']({ id: message.target!.id })
    if (button === 'addPlugin' || button === 'skipPlugin') delete this.#state.messages[message.id]
    if (button === 'skip') delete this.#state.messages[message.id]
    if (button === 'retry') {
      this.fail(false)
      this.#withdraw('pad.failed')
    }
    if (button === 'accept') this.#applyProposal()
    if (button === 'undo') {
      delete this.#state.pads.meeting
      this.#removeFader('ai')
      message.outcome = 'undone'
    }
    if (button === 'keep') message.outcome = 'kept'
    if (message.outcome) Object.assign(message, { buttons: [], read: true })
    if (button === 'accept' || button === 'reject') delete this.#state.messages[message.id]
    return { status: 'done' }
  }

  #removeFader(id: string) {
    const fader = this.#state.faders[id]
    if (!fader) return
    const order = this.#order.get(fader.group)!
    const index = order.indexOf(id)
    order.splice(index, 1)
    delete this.#state.faders[id]
    this.#removed.set(id, fader)
    return () => {
      order.splice(index, 0, id)
      this.#state.faders[id] = fader
    }
  }

  /** 加到群組；總推桿在最後時排在它前面。 */
  #joinGroup(group: string, id: string) {
    const order = this.#order.get(group)!
    order.splice(order.at(-1) === group ? -1 : order.length, 0, id)
  }

  /** 記住怎麼復原，回傳它的代號。 */
  #undoable(restore: (() => void) | undefined): { undo: string } {
    if (!restore) throw new ApiError('notFound', '沒有這個項目')
    const undo = `u${this.#nextId++}`
    this.#undo.set(undo, restore)
    return { undo }
  }

  /** 這條路由的推桿；同一條不能有兩支。 */
  #routeUser(group: string, source: string, own?: string): string | null {
    const faders = Object.values(this.#state.faders)
    return faders.find((fader) => fader.group === group && fader.source === source && fader.id !== own)?.id ?? null
  }

  #routed = (group: string, source: string) =>
    !UNROUTED.some(([toGroup, fromSource]) => toGroup === group && fromSource === source)

  /** 來源的裝置不在。 */
  loseSource(id: string) {
    this.#scene(() => {
      this.#state.sources.find((source) => source.id === id)!.availability = 'absent'
    })
  }

  /** 在軟體裡中斷路由；插件問到時列成沒有接通。 */
  unlink(id: string) {
    this.#scene(() => Object.assign(this.#state.faders[id], { availability: 'unlinked', removable: true }))
  }

  #proposalItems(): Message['items'] {
    const name = { key: 'name.fader', args: { fader: 'Chat', group: '虛擬麥克風' } }
    return [
      {
        title: { key: 'change.pad.add', args: { pad: padText('meeting', this.#locale)! } },
        body: [
          { key: 'action.mute.on', args: { target: 'Browser' } },
          { key: 'action.volume', args: { target: 'System', db: -20 } },
        ],
        target: { type: 'pad', id: 'meeting' },
      },
      {
        title: { key: 'change.fader.add', args: { fader: name } },
        body: [{ key: 'field.newRoute', args: { source: 'Chat' } }],
        target: { type: 'fader', id: 'ai' },
      },
    ]
  }

  #applyProposal() {
    this.#state.pads.meeting = meetingPad(this.#locale)
    this.#state.faders.ai = createFader('ai', 'vmic', 'matrix', 'chat', 0, { mute: true })
    this.#joinGroup('vmic', 'ai')
    this.#post({
      kind: 'change.applied',
      level: 'info',
      title: { key: 'change.applied', args: { client: { key: 'client.ai' } } },
      items: this.#proposalItems(),
      buttons: [
        { id: 'undo', label: { key: 'button.undo' }, primary: false },
        { id: 'keep', label: { key: 'button.keep' }, primary: false },
      ],
      attention: true,
    })
  }

  get #locale() {
    const { language } = this.#state.settings
    return language === 'system' ? this.#systemLocale : language
  }

  /** 使用這個插件的排法時畫面停住了，先不載入。 */
  setStuck(id: string) {
    this.#scene(() => {
      const plugin = this.#state.plugins[id]
      plugin.layouts = { ...NO_MODULE, state: 'failed', problem: 'stuck' }
      this.#post({
        kind: 'views.withheld',
        level: 'warning',
        title: { key: 'views.withheld' },
        body: { key: 'views.withheld.stuck' },
        items: [{ title: plugin.name, body: [{ key: 'ability.layouts' }], target: null }],
        buttons: [{ id: 'tryViews', label: { key: 'button.tryViews' }, primary: true }],
        attention: true,
      })
    })
  }

  /** 再試一次先不載入的插件。 */
  #tryViews(plugins: Plugin[]) {
    for (const plugin of plugins) if (plugin.layouts?.state === 'failed') this.#publish(plugin)
    this.#withdraw('views.withheld')
  }

  #loads = 1

  /** 插件在畫面裡執行的檔案都不能用了；重新啟用後恢復。 */
  breakModules(id: string) {
    this.#scene(() => {
      const plugin = this.#state.plugins[id]
      for (const ability of MODULES) if (plugin[ability]) plugin[ability] = { ...NO_MODULE, state: 'failed', problem: 'unreadable' }
    })
  }

  /** 開放畫面重新載入插件的檔案。 */
  #publish(plugin: Plugin) {
    for (const ability of MODULES) {
      if (plugin[ability]) plugin[ability] = { state: 'loading', load: ++this.#loads, problem: null, items: [] }
    }
  }

  // ---- 情境：由預覽頁與測試觸發 ----

  /** 執行後送出變更。 */
  #scene(run: () => void) {
    run()
    this.#commit()
  }

  setOffline(on: boolean) {
    this.#scene(() => {
      this.scenario.offline = on
      this.#state.plugins.matrix.state = on ? 'offline' : 'connected'
      if (!on) return this.#withdraw('plugin.offline')
      this.#post({
        kind: 'plugin.offline',
        level: 'warning',
        title: { key: 'plugin.offline', args: { plugin: 'Matrix' } },
        body: say('matrix', 'offline'),
        target: { type: 'plugin', id: 'matrix' },
      })
    })
  }

  /** 第一次開啟：只有 Windows，而且還在啟動；沒有按鈕。`found` 是 Matrix 正在執行，看完教學才提示。 */
  firstRun(found = false) {
    if (!this.scenario.windows) this.setWindows(true)
    this.#scene(() => {
      this.#methods['plugin.disable']({ id: 'matrix' })
      Object.assign(this.#state.plugins.windows, { state: 'starting', listed: false })
      this.#state.pads = {}
      this.#state.remembered.seen = []
      this.#found = found
    })
  }

  /** 插件列出裝置與程式。 */
  listWindows() {
    this.#scene(() => Object.assign(this.#state.plugins.windows, { state: 'connected', listed: true }))
  }

  /** 偵測到 Matrix 正在執行，還沒提示。 */
  #found = false

  #offerFound() {
    if (!this.#found) return
    this.#found = false
    const args = { plugin: 'Matrix' }
    this.#post({
      kind: 'plugin.detected',
      level: 'info',
      title: { key: 'plugin.detected', args },
      body: { key: 'plugin.detected.body', args },
      buttons: [
        { id: 'skipPlugin', label: { key: 'button.skipPlugin', args }, primary: false },
        { id: 'addPlugin', label: { key: 'button.addPlugin', args }, primary: true },
      ],
      target: { type: 'plugin', id: 'matrix' },
      attention: true,
    })
  }

  /** 還沒看過教學。 */
  startTour() {
    this.#scene(() => (this.#state.remembered.seen = []))
  }

  /** 加入一個選項：插件宣告什麼，畫面就有什麼，不看是哪個插件。 */
  addOption(option: Declared) {
    this.#scene(() => (this.#state.options[option.id] = createOption(option)))
  }

  /** 改變插件、推桿或選項的狀態。 */
  change(what: 'plugins' | 'groups' | 'faders' | 'options', id: string, change: object) {
    this.#scene(() => Object.assign(this.#state[what][id], change))
  }

  setPluginState(id: PluginId, state: Plugin['state']) {
    this.#scene(() => (this.#state.plugins[id].state = state))
  }

  /** Windows 沒有摘要；加上後，狀態列會有兩個。 */
  addWindowsSummary(value: string, more: Partial<Plugin['summary']> = {}) {
    this.#scene(() => (this.#windowsSummary = { name: value, value, icon: null, note: null, action: null, hidden: false, ...more }))
  }

  setWindows(on: boolean) {
    this.#scene(() => {
      this.scenario.windows = on
      const { plugins, groups, faders, options, commands } = this.#state
      if (on) {
        const section = windowsSection()
        plugins.windows = plugin('windows')
        for (const group of section.groups) {
          groups[group.id] = group
          this.#order.set(group.id, group.faders)
        }
        for (const fader of section.faders) faders[fader.id] = fader
        for (const option of windowsOptions(section)) options[option.id] = option
        this.#groupOrder.push(...section.groups.map((group) => group.id))
        return
      }
      this.scenario.unplugged = false
      delete plugins.windows
      for (const items of [groups, faders, options, commands]) {
        for (const id in items) if (items[id].plugin === 'windows') delete items[id]
      }
      this.#groupOrder = this.#groupOrder.filter((id) => id in groups)
    })
  }

  /** 裝了更多提供虛擬音效格式的 App。 */
  addFormats() {
    this.#scene(() => {
      for (const { displaySet, items } of Object.values(this.#state.options)) if (displaySet) items.push(...extraFormats())
      for (const command of formatCommands()) this.#state.commands[command.id] = command
    })
  }

  /** 兩個插件共 12 個輸出，用來看清單、選擇列與分頁放不放得下。 */
  addManyOutputs() {
    if (!this.scenario.windows) this.setWindows(true)
    this.#scene(() => {
      const { groups, faders, options } = this.#state
      for (const section of extraSections()) {
        for (const group of section.groups) {
          groups[group.id] = group
          this.#order.set(group.id, group.faders)
        }
        for (const fader of section.faders) faders[fader.id] = fader
      }
      for (const [id, [name, icon]] of Object.entries(DEVICE_NAMES)) {
        groups[id].defaultName = name
        this.#chooseIcon(id, icon)
      }
      const ofWindows = <T extends { plugin: string }>(items: Record<string, T>) =>
        Object.values(items).filter((item) => item.plugin === 'windows')
      const windows = { groups: ofWindows(groups), faders: ofWindows(faders) }
      for (const option of windowsOptions(windows)) options[option.id] = option
      this.#groupOrder = [...TWELVE_OUTPUTS]
    })
  }

  /** 加入 1、2、6、8 聲道的來源與兩個 8 聲道的輸出。 */
  addSurround() {
    this.#scene(() => {
      const { groups, faders, sources } = surround()
      for (const group of groups) {
        this.#state.groups[group.id] = group
        this.#order.set(group.id, group.faders)
        this.#groupOrder.push(group.id)
      }
      for (const fader of faders) this.#state.faders[fader.id] = fader
      this.#state.sources.push(...sources)
    })
  }

  /** 移除一個裝置：Matrix 的推桿顯示虛線框，等裝置回來。 */
  setUnplugged(on: boolean) {
    this.#scene(() => {
      this.scenario.unplugged = on
      for (const id of ['f1', 'f5']) this.#state.faders[id].availability = on ? 'absent' : 'active'
    })
  }

  /** 輸出的裝置停止：總輸出與底下的推桿都不能操作。 */
  setStopped(group: string, on: boolean) {
    this.#scene(() => {
      const { groups, faders } = this.#state
      for (const item of [groups[group], ...groups[group].faders.map((id) => faders[id])])
        item.availability = on ? 'absent' : 'active'
    })
  }

  /** 程式開始或停止播放。 */
  setPlaying(ids: readonly string[], on: boolean) {
    this.#scene(() => {
      for (const id of ids) this.#state.faders[id].availability = on ? 'active' : 'idle'
    })
  }

  setHot(on: boolean) {
    this.scenario.hot = on
  }

  setLimited(on: boolean) {
    this.#scene(() => {
      this.scenario.limited = on
      this.#state.plugins.matrix.warning = on
      if (!on) return this.#withdraw('plugin.notice')
      for (const fader of Object.values(this.#state.faders)) {
        if (typeof fader.db === 'number') fader.db = Math.min(0, fader.db)
      }
      this.#post({
        kind: 'plugin.notice',
        level: 'warning',
        title: say('matrix', 'limit.title'),
        body: say('matrix', 'limit.body'),
        buttons: [{ id: '0', label: say('matrix', 'unlimit'), primary: false }],
        target: { type: 'plugin', id: 'matrix' },
      })
    })
  }

  fail(on: boolean) {
    this.#scene(() => {
      this.scenario.padFails = on
      if (!on) return this.#withdraw('pad.failed')
      const text: Say = this.#state.pads.micall.text
      this.#post({
        kind: 'pad.failed',
        level: 'warning',
        title: { key: 'pad.failed', args: { pad: text } },
        items: [
          {
            title: { key: 'name.fader', args: { fader: '麥克風', group: '虛擬麥克風' } },
            body: [say('matrix', 'noReply')],
            target: { type: 'fader', id: 'f9' },
          },
        ],
        buttons: [{ id: 'retry', label: { key: 'button.retry' }, primary: false }],
        target: { type: 'pad', id: 'micall' },
        attention: true,
      })
    })
  }

  /** `times` 是同樣的變更重複幾次，用來看內容很多時放不放得下。 */
  propose(times = 1) {
    this.#scene(() => {
      if (this.#state.pads.meeting) {
        delete this.#state.pads.meeting
        this.#removeFader('ai')
        this.#withdraw('change.applied')
      }
      this.#post({
        kind: 'change.proposal',
        level: 'info',
        title: { key: 'change.proposal', args: { client: { key: 'client.ai' } } },
        items: Array.from({ length: times }, () => this.#proposalItems()).flat(),
        buttons: [
          { id: 'reject', label: { key: 'button.reject' }, primary: false },
          { id: 'accept', label: { key: 'button.accept' }, primary: true },
        ],
        attention: true,
      })
    })
  }

  addTalkPad() {
    this.#scene(() => (this.#state.pads.talk = talkPad(this.#locale)))
  }

  /** 送出任意內容的訊息，用來看排版。 */
  addMessage(message: NewMessage) {
    this.#scene(() => void this.#post(message))
  }

  /** 更新的狀態；下載與安裝由測試一步一步推進。 */
  setUpdate(change: Partial<Update>) {
    this.#scene(() => Object.assign(this.#state.update, change))
  }

  /** 自動檢查到新版。 */
  offerUpdate(version: string, notes: string, beta = false) {
    this.#scene(() => {
      const { update } = this.#state
      Object.assign(update, { state: 'available', version, beta, notes })
      this.#post({
        kind: 'update.available',
        level: 'info',
        title: { key: 'update.available', args: { version: beta ? { key: 'update.beta', args: { version } } : version } },
        body: notes,
        buttons: [
          { id: 'skip', label: { key: 'button.skip' }, primary: false },
          update.canInstall
            ? { id: 'install', label: { key: 'button.install' }, primary: true }
            : { id: 'openPage', label: { key: 'button.openPage' }, primary: true },
        ],
        attention: true,
      })
    })
  }

  setIcon(id: string, name: string) {
    this.#scene(() => this.#chooseIcon(id, name))
  }

  /** 群組和總推桿共用同一個圖示。 */
  #chooseIcon(id: string, name: string) {
    const { groups, faders } = this.#state
    faders[id].icon = { builtin: name }
    if (groups[id]) groups[id].icon = { builtin: name }
  }

  setDeviceName(id: string, name: string) {
    this.#scene(() => (this.#state.groups[id].defaultName = name))
  }

  setPadText(id: string, text: string) {
    this.#scene(() => (this.#state.pads[id].text = text))
  }

  /** 模擬在別的地方改了音量。 */
  changeElsewhere(id: string, db: Db) {
    this.#scene(() => {
      const fader = this.#state.faders[id]
      if (fader.heldBy === null) fader.db = db
    })
  }

  // ---- 控制接口 ----

  #methods: Handlers = {
    'state.subscribe': () => this.#state,
    'state.get': () => this.#state,
    'meters.unsubscribe': () => {
      this.#meterColumns = []
      return {}
    },
    'meters.subscribe': ({ faders, sources = [] }) => {
      const counts = [
        ...faders.map((id) => [id, this.#state.faders[id]?.channels ?? 0] as const),
        ...sources.map((id) => [id, SOURCES[id as SourceId].channels] as const),
      ]
      this.#meterColumns = counts.flatMap(([id, count]) => Array.from({ length: count }, (_, channel) => ({ id, channel })))
      return { version: ++this.#meterVersion, columns: this.#meterColumns }
    },
    'plugin.texts': ({ plugin, language }) => ({ texts: pluginTexts(plugin, language) }),
    'plugin.icon': ({ icon }) => ({ type: 'image/svg+xml', data: btoa(pluginIcon(icon)) }),
    'fader.set': ({ id, db }) => {
      const fader = this.#fader(id)
      if (typeof db === 'number') db = Math.min(db, fader.range!.max as number)
      fader.db = db
      return { db }
    },
    'fader.mute': ({ id, mute }) => {
      this.#fader(id).mute = mute
      return {}
    },
    'fader.solo': ({ id, solo }) => {
      this.#fader(id).solo = solo
      return {}
    },
    'fader.hold': ({ id, held }) => {
      this.#fader(id).heldBy = held ? 'window' : null
      return {}
    },
    'fader.add': ({ group, source, name }) => {
      const user = this.#routeUser(group, source)
      if (user) throw new ApiError('conflict', user)
      const id = `f${100 + this.#nextId++}`
      this.#state.faders[id] = createFader(id, group, 'matrix', source as SourceId, 0, {
        name: name ?? null,
        mute: !this.#routed(group, source),
      })
      this.#joinGroup(group, id)
      return { id }
    },
    'fader.update': ({ id, screen, hidden, locked, source, maxDb, name, color, icon, title, style }) => {
      const { faders } = this.#state
      const fader = faders[id]
      if (!fader) throw new ApiError('notFound', id)
      if (source !== undefined && (source !== fader.source || fader.removable)) {
        const user = this.#routeUser(fader.group, source, id)
        if (user) throw new ApiError('conflict', user)
        Object.assign(fader, {
          source,
          kinds: [source],
          defaultNames: [SOURCES[source as SourceId].name],
          mute: fader.removable || !this.#routed(fader.group, source),
          availability: 'active',
          removable: false,
        })
      }
      const looks = { name, color, icon, title, style }
      const written = Object.values(looks).filter((value) => value !== undefined)
      if (written.length > 0) {
        this.#changeLook([fader], looks)
        const isCleared = written.length === 5 && written.every((value) => value === null)
        fader.ownLook = fader.source !== null && !isCleared
        const same = isCleared && Object.values(faders).find((other) => other !== fader && other.source === fader.source && !other.ownLook)
        if (same) Object.assign(fader, { name: same.name, color: same.color, icon: same.icon, title: same.title, style: same.style })
      }
      if (locked !== undefined) {
        const { faders: shown } = this.#state.groups[fader.group]
        // 先存下畫面上的順序，鎖定後其他推桿才不會移動
        this.#order.set(fader.group, [...shown])
        fader.slot = locked ? shown.indexOf(id) : null
      }
      if (hidden !== undefined) on(fader, screen).hidden = hidden
      if (maxDb !== undefined) fader.maxDb = maxDb
      return {}
    },
    'source.update': ({ id, ...looks }) => {
      this.#changeLook(Object.values(this.#state.faders).filter(({ source, ownLook }) => source === id && !ownLook), looks)
      return {}
    },
    'fader.remove': ({ id }) => {
      if (!this.#state.faders[id]?.removable) throw new ApiError('unsupported', id)
      return this.#undoable(this.#removeFader(id))
    },
    'fader.order': ({ group, ids }) => {
      this.#order.set(group, rearrange(this.#order.get(group)!, ids))
      return {}
    },
    'group.order': ({ ids }) => {
      this.#groupOrder = rearrange(this.#groupOrder, ids)
      return {}
    },
    'group.arrange': ({ layout, screen, order = [], data = {}, shared, folded = {} }) => {
      const { groups } = this.#state
      const { layoutShared } = on(this.#state, screen)
      for (const id of Object.keys({ ...data, ...folded })) if (!(id in groups)) throw new ApiError('notFound', id)
      this.#groupOrder = rearrange(this.#groupOrder, order)
      for (const [id, value] of Object.entries(data)) {
        if (value === null) delete groups[id].layoutData[layout]
        else groups[id].layoutData[layout] = structuredClone(value)
      }
      for (const [id, value] of Object.entries(folded)) on(groups[id], screen).folded = value
      if (shared === null) delete layoutShared[layout]
      else if (shared !== undefined) layoutShared[layout] = structuredClone(shared)
      return {}
    },
    'group.update': ({ id, screen, name, hidden, folded }) => {
      const group = this.#state.groups[id]
      if (folded !== undefined) on(group, screen).folded = folded
      if (name !== undefined) group.name = name?.trim() || null
      if (hidden !== undefined) on(group, screen).hidden = hidden
      return {}
    },
    'edit.begin': () => {
      this.#isEditing = true
      this.#steps.next()
      return {}
    },
    'edit.end': () => {
      this.#isEditing = false
      return {}
    },
    'edit.step': () => {
      this.#steps.next()
      return {}
    },
    'edit.undo': () => ({ status: this.#isEditing ? this.#steps.undoLast(this.layout(), this.#restore) : 'nothing' }),
    'changes.undo': ({ undo }) => {
      if (this.#isEditing && this.#steps.has(undo)) {
        this.#steps.undo(undo, this.layout(), this.#restore)
        return {}
      }
      const restore = this.#undo.get(undo)
      if (!restore) throw new ApiError('notFound', undo)
      this.#undo.delete(undo)
      restore()
      return {}
    },
    'pad.add': (setup) => {
      const id = `p${this.#nextId++}`
      this.#checkPlace({ ...setup, id })
      const pad = createPad(id, setup.x, setup.y, this.#locale, structuredClone(setup))
      pad.function = this.#captured(pad.function)
      this.#state.pads[id] = pad
      return { id }
    },
    'pad.update': ({ id, style, ...change }) => {
      const pad = this.#state.pads[id]
      if (!pad) throw new ApiError('notFound', id)
      if (change.function) {
        this.#stop(id)
        change.function = this.#captured(change.function)
      }
      Object.assign(pad, structuredClone(change))
      Object.assign(pad.style, style)
      return {}
    },
    'pad.place': ({ pads }) => {
      const before = pads.map(({ id }) => ({ ...this.#state.pads[id] }))
      for (const place of pads) Object.assign(this.#state.pads[place.id], place)
      try {
        for (const place of pads) this.#checkPlace(place)
      } catch (error) {
        for (const pad of before) this.#state.pads[pad.id] = pad
        throw error
      }
      return {}
    },
    'pad.remove': ({ id }) => {
      const pad = this.#state.pads[id]
      this.#stop(id)
      delete this.#state.pads[id]
      this.#removed.set(id, pad)
      const shortcuts = { ...this.#shortcuts }
      delete this.#shortcuts[id]
      return this.#undoable(pad && (() => {
        this.#state.pads[id] = pad
        this.#returnShortcuts({ ...this.#shortcuts, ...(id in shortcuts && { [id]: shortcuts[id] }) })
      }))
    },
    'shortcut.set': ({ id, keys = this.#keysOf(id), global: wanted, replace = false }) => {
      const global = (wanted ?? this.#isGlobal(id)) && keys !== null
      if (!this.#shortcutUsers.includes(id)) throw new ApiError('notFound', id)
      if (FEATURES.some((one) => one.id === id && one.fixed)) throw new ApiError('unsupported', id)
      if (keys !== null) {
        if (/^(Shift\+)?(Arrow\w+|Tab|Enter|NumpadEnter|Space|Escape)$/.test(keys)) throw new ApiError('invalidParams', keys, 'navigation')
        if (/Alt\+.*F4$/.test(keys)) throw new ApiError('invalidParams', keys, 'system')
        const blocked = global ? this.#blockedOf(id, keys) : null
        if (blocked && (wanted !== undefined || blocked === 'typing')) throw new ApiError('invalidParams', keys, blocked)
        const user = this.#shortcutUsers.find((other) => other !== id && this.#keysOf(other) === keys)
        if (user !== undefined) {
          if (!replace || FEATURES.some((one) => one.id === user && one.fixed)) throw new ApiError('conflict', user, user)
          this.#shortcuts[user] = { keys: null, global: false }
          this.#letGo(user)
        }
      }
      this.#shortcuts[id] = { keys, global }
      this.#letGo(id)
      return {}
    },
    'window.toggle': () => {
      this.windowToggles++
      return {}
    },
    'shortcut.record': ({ on }) => {
      this.isRecording = on
      return {}
    },
    'pad.press': ({ id, at }) => {
      const pad = this.#pad(id)
      if (this.scenario.padFails && id === 'micall') this.fail(false)
      return { status: this.#runnerOf(pad).press(at, () => this.#isConfirmed(`pad\n${id}\n${JSON.stringify(at ?? [])}`)) }
    },
    'pad.release': ({ id }) => {
      this.#runners.get(id)?.release()
      return {}
    },
    'pad.close': ({ id }) => {
      this.#runners.get(id)?.close()
      return {}
    },
    'function.run': ({ function: fn }) => {
      const key = `run\n${JSON.stringify(fn)}`
      const runner = this.#runnerOf({ id: key, function: fn })
      if (runner.state.problems.length > 0) throw new ApiError('notFound', key)
      const status = runner.press(undefined, () => this.#isConfirmed(key))
      runner.release()
      if (status !== 'menu') return { status }
      runner.close()
      throw new ApiError('invalidParams', key)
    },
    'option.item.update': ({ id, item, hidden }) => {
      const same = this.#sameItems(id, item)
      if (same.length === 0) throw new ApiError('notFound', id)
      for (const entry of same) entry.listed = !hidden
      return {}
    },
    'message.read': ({ ids }) => {
      for (const message of Object.values(this.#state.messages)) {
        if (!ids || ids.includes(message.id)) message.read = true
      }
      return {}
    },
    'message.dismiss': ({ id }) => {
      delete this.#state.messages[id]
      return {}
    },
    'message.clear': () => {
      const kept = new Set(['plugin.offline', 'plugin.notice', 'change.proposal'])
      for (const { id, kind } of Object.values(this.#state.messages)) {
        if (!kept.has(kind)) delete this.#state.messages[id]
      }
      return {}
    },
    'message.act': ({ id, button }) => {
      const message = this.#state.messages[id]
      if (!message) throw new ApiError('notFound', id)
      return this.#act(message, button)
    },
    'logs.open': () => ({}),
    'logs.export': () => {
      if (this.exported instanceof Error) throw new ApiError('failed', this.exported.message)
      return { saved: this.exported }
    },
    'image.choose': () => {
      const { chosenImage: name } = this
      if (name instanceof Error) throw new ApiError('failed', name.message)
      if (name !== null) {
        this.#state.settings.background.place = { ...DEFAULT_SETTINGS.background.place }
        this.#state.remembered.image = { name }
      }
      return { name }
    },
    'plugin.enable': ({ id }) => {
      const plugin = this.#state.plugins[id]
      Object.assign(plugin, { enabled: true, state: plugin.provides.includes('device') ? 'connected' : 'active' })
      this.#publish(plugin)
      return {}
    },
    'plugin.disable': ({ id }) => {
      const plugin = this.#state.plugins[id]
      if (plugin.builtin && !plugin.provides.includes('device') && (plugin.layouts || plugin.styles)) throw new ApiError('unsupported', id)
      Object.assign(plugin, { enabled: false, state: 'disabled' })
      this.#leave(id)
      for (const ability of MODULES) if (plugin[ability]) plugin[ability] = { ...NO_MODULE }
      return {}
    },
    'plugin.restart': ({ id }) => {
      const plugin = this.#state.plugins[id]
      if (MODULES.some((ability) => plugin[ability]?.state === 'failed')) this.#tryViews([plugin])
      else plugin.state = 'connected'
      return {}
    },
    'plugin.add': () => {
      const chosen = this.chosenPlugin
      if (chosen === 'conflict' || chosen === 'invalidParams' || chosen === 'unsupported') throw new ApiError(chosen, '')
      if (chosen === null) return { id: null }
      this.#state.plugins.external = {
        ...plugin('matrix'),
        id: 'external',
        name: chosen,
        builtin: false,
        order: 0,
        enabled: false,
        provides: this.chosenAbilities,
        state: 'disabled',
        ...Object.fromEntries(MODULES.map((ability) => [ability, this.chosenAbilities.includes(ability) ? { ...NO_MODULE } : null])),
      }
      return { id: 'external' }
    },
    'plugin.remove': ({ id }) => {
      this.#state.plugins[id].enabled = false
      this.#leave(id)
      delete this.#state.plugins[id]
      return {}
    },
    'plugin.configure': ({ id, values }) => {
      if (values.port === 1) return { status: 'refused', reason: say('matrix', 'portUsed') }
      if (values.name === '') return { status: 'refused', reason: null }
      this.#configured[id] = { ...this.#configured[id], ...values }
      return { status: 'done' }
    },
    'plugin.window': ({ id }) => {
      this.openedWindows.push(id)
      return { status: 'done' }
    },
    'access.set': ({ client, level }) => {
      this.#state.access[client] = level
      return {}
    },
    'update.check': () => {
      Object.assign(this.#state.update, { state: 'checking', problem: null })
      return {}
    },
    'update.install': () => {
      if (this.#state.update.canInstall) Object.assign(this.#state.update, { state: 'downloading', percent: 0 })
      else this.openedDownloads++
      return {}
    },
    'page.activity': ({ busy }) => {
      this.activity.push(busy)
      return {}
    },
    'page.seen': ({ guide }) => {
      this.#state.remembered.seen.push(guide)
      if (guide === 'tour') this.#offerFound()
      return {}
    },
    'page.fold': ({ section, folded, screen }) => {
      const saved = on(this.#state.remembered, screen)
      saved.folded = saved.folded.filter((one) => one !== section)
      if (folded) saved.folded.push(section)
      return {}
    },
    'page.module': ({ plugin, ability, load, items }) => {
      const current = this.#state.plugins[plugin][ability]
      if (current?.load !== load) return {}
      this.#state.plugins[plugin][ability] = items
        ? { ...current, state: 'ready', items }
        : { ...current, state: 'failed', load: null, problem: 'invalid' }
      return {}
    },
    'access.setup': () => ({ command: 'C:\\SoundFader\\soundfader-mcp.exe', args: [] }),
    'settings.update': (change) => {
      const { settings } = this.#state
      for (const [field, options, ability] of CHOICES) switchOptions(settings[options], settings[field], change[field], this.#declared(ability))
      const { background, sizes, widgets, ...rest } = change
      Object.assign(settings, Object.fromEntries(Object.entries(rest).filter(([field]) => !(OPTION_FIELDS as readonly string[]).includes(field))))
      settings.background = changeBackground(settings.background, background)
      Object.assign(settings.sizes, sizes)
      Object.assign(settings.widgets, widgets)
      for (const field of OPTION_FIELDS) {
        const saved = settings[field]
        for (const [id, options] of Object.entries(change[field] ?? {})) saved[id] = options ? { ...saved[id], ...options } : {}
      }
      this.#noteUsed()
      if (change.soloButton === false) for (const fader of Object.values(this.#state.faders)) fader.solo = false
      if (change.language) this.#translatePads()
      if (change.betaUpdates === false && this.#state.update.beta) {
        Object.assign(this.#state.update, { state: 'idle', version: null, beta: false, notes: null, percent: null })
        this.#withdraw('update.available')
      }
      return {}
    },
  }

  /** 目前載入的宣告。 */
  #declared = (ability: 'layouts' | 'styles') => (id: string) =>
    this.#state.plugins[id.split('/')[0]]?.[ability]?.items.filter((item) => item.id === id).map(({ options = [] }) => options)[0]

  /** 用過的排法與樣式，最近的在最後面。 */
  #used: Record<(typeof CHOICES)[number][0], string[]> = { layout: [], style: [], flyout: [], flyoutStyle: [] }

  #noteUsed() {
    const { settings } = this.#state
    for (const [kind] of CHOICES) this.#used[kind] = [...this.#used[kind].filter((id) => id !== settings[kind]), settings[kind]]
  }

  /** 正在用這個插件的排法或樣式時，換回上一個還在的。 */
  #leave(plugin: string) {
    this.#noteUsed()
    const { settings, plugins } = this.#state
    for (const [kind] of CHOICES) {
      if (settings[kind].split('/')[0] !== plugin) continue
      const last = this.#used[kind].findLast((id) => plugins[id.split('/')[0]]?.enabled)
      this.#methods['settings.update']({ [kind]: last ?? DEFAULT_SETTINGS[kind] })
    }
  }

  #checkPlace(place: Pick<Pad, 'id' | 'x' | 'y' | 'w' | 'h'>) {
    if (!isFree(place, Object.values(this.#state.pads), 4, [place.id])) throw new ApiError('conflict', place.id)
  }

  #changeLook(faders: Fader[], { name, color, icon, title, style }: LookChange) {
    const { settings } = this.#state
    if (style != null && faders.length > 0) {
      settings.styleOptions[settings.style] ??= {}
      switchOptions(settings.styleOptions, faders[0].style ?? settings.style, style, this.#declared('styles'))
    }
    for (const fader of faders) {
      if (name !== undefined) fader.name = name?.trim() || null
      if (color !== undefined) fader.color = color ?? (fader.master ? '#dfe6f2' : '#35e0c2')
      if (icon !== undefined) fader.icon = icon === null ? this.#originalIcon(fader) : { builtin: icon }
      if (title !== undefined) fader.title = title
      if (style !== undefined) fader.style = style
    }
  }

  /** 程式用插件提供的圖示，其他的沒有預設圖示。 */
  #originalIcon = ({ plugin, source }: Fader) =>
    plugin === 'windows' && source !== null ? { plugin, id: source } : null

  #translatePads() {
    for (const pad of Object.values(this.#state.pads)) {
      pad.text = padText(pad.id, this.#locale) ?? pad.text
    }
  }

  /** 選項的一個項目；有 `displaySet` 時是共用的每個選項裡的同一項。 */
  #sameItems(id: string, item: string) {
    const { options } = this.#state
    const set = options[id]?.displaySet?.id
    return Object.values(options)
      .filter((option) => option.id === id || (set !== undefined && option.displaySet?.id === set))
      .flatMap(({ items }) => items.filter((entry) => entry.id === item))
  }

  /** 過一會才知道沒有授權，維持原本使用的格式。 */
  #refuseLicense(id: string, item: string) {
    const option = this.#state.options[id]
    const before = option.value
    Object.assign(option, { value: item, pending: true })
    this.#later(LICENSE_MS, () => {
      Object.assign(option, { value: before, pending: false })
      const mark = licenseMark(item)!
      for (const entry of this.#sameItems(id, item)) Object.assign(entry, { state: 'needsAction', mark })
      this.#post({
        kind: 'option.failed',
        level: 'warning',
        title: { key: 'option.failed', args: { option: option.name } },
        body: mark.note,
        attention: true,
      })
    })
  }

  /** 移到項目代表的群組：每個群組是不同的推桿，原本的不再列出。自行指定輸出的程式移不動。 */
  #moveApp(id: string, optionId: string, item: string) {
    const { faders, options } = this.#state
    const option = options[optionId]
    const app = faders[id]
    option.pending = true
    this.#later(MOVE_MS, () => {
      if (faders[id] !== app) return
      option.pending = false
      const isOwn = app.source === 'Discord'
      if (isOwn || this.refusing.has(optionId)) {
        this.#post({
          kind: 'option.failed',
          level: 'info',
          title: { key: 'option.failed', args: { option: option.name } },
          body: isOwn ? say('windows', 'ownOutput', { app: 'Discord' }) : { key: 'reason.notApplied' },
          attention: true,
        })
        return
      }
      option.value = item
      const target = option.items.find((one) => one.id === item)!.group ?? options['windows/default'].value!
      if (target === app.group) return
      const [own] = id.split('@')
      const isSame = (other: Fader) =>
        other.id.split('@')[0] === own || (app.plugin === 'windows' && other.source === app.source)
      let there = Object.values(faders).find((other) => other.group === target && isSame(other))?.id
      if (there === undefined) {
        there = `${own}@${target}`
        faders[there] = { ...app, id: there, group: target, slot: null }
        this.#joinGroup(target, there)
      }
      // 音量屬於各自的位置；示範時沿用原本的
      Object.assign(faders[there], { listed: true, db: app.db, mute: app.mute })
      app.listed = false
      option.targets = [there]
    })
  }
}
