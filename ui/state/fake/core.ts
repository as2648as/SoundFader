/** 假的核心：照控制接口回應，規則只做到能讓畫面走到每種狀態。 */
import { systemLocale, type Locale } from '../../i18n/index.svelte.ts'
import { arrange } from '../../layout/order.ts'
import { allPairs, overlap } from '../../layout/routes.ts'
import {
  ApiError,
  type Action,
  type Changed,
  type Connection,
  type ConnectionHandlers,
  type Db,
  type Fader,
  type Message,
  type Method,
  type Pad,
  type Params,
  type Plugin,
  type Pressed,
  type Result,
  type Route,
  type Say,
  type Settings,
  type Snapshot,
} from '../api.ts'
import {
  DEFAULT_SETTINGS,
  SOURCES,
  UNROUTED,
  appIcon,
  defaultPads,
  fader as createFader,
  matrixSection,
  matrixSources,
  meetingPad,
  padText,
  plugin,
  pluginTexts,
  say,
  talkPad,
  windowsOptions,
  windowsSection,
  type PluginId,
  type SourceId,
} from './data.ts'
import { FakeLevels } from './levels.ts'

const FRAME_MS = 33
const CONFIRM_MS = 3000
const RESTART_MS = 1800
const MOVE_MS = 900
const HOT_BOOST = 20

const COLLECTIONS = ['plugins', 'groups', 'faders', 'pads', 'options', 'switches', 'commands', 'messages'] as const
const WHOLES = ['groupOrder', 'scenes', 'sources', 'settings', 'access'] as const

type Handlers = { [M in Method]: (params: Params<M>) => Result<M> }

/** 一支推桿要改成的值。 */
interface Goal {
  db?: Db
  mute?: boolean
}
type Plan = Map<string, Goal>

/** 每支推桿左右聲道的 dB。 */
export type StillLevels = Record<string, readonly [number, number]>

export interface Scenario {
  offline: boolean
  windows: boolean
  unplugged: boolean
  hot: boolean
  limited: boolean
  padFails: boolean
}

export class FakeCore implements Connection {
  #state: Snapshot
  /** 上一次送出的內容，用來找出有變的部分。 */
  #sent: Snapshot
  #handlers: ConnectionHandlers | null = null
  #levels = new FakeLevels()
  /** 固定的電平；null 時持續變動。截圖比對用。 */
  #still: StillLevels | null = null
  #meterIds: string[] = []
  #meterVersion = 0
  /** 按下後還沒恢復的按鈕，記住原本的值。 */
  #engaged = new Map<string, { from: Plan; to: Plan }>()
  #armed: string | null = null
  #armTimer: ReturnType<typeof setTimeout> | undefined
  #nextId = 1
  /** 群組與推桿原本的順序，不受隱藏與鎖定影響。 */
  #groupOrder: string[]
  #order = new Map<string, string[]>()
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
      plugins: byId([plugin('matrix')]),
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
          enabled: true,
        },
      },
      messages: {},
      groupOrder: groups.map((group) => group.id),
      scenes: [],
      sources: matrixSources(),
      settings: { ...structuredClone(DEFAULT_SETTINGS), ...settings },
      access: { ai: 'off' },
    }
    this.#derive()
    this.#sent = structuredClone(this.#state)
  }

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
    const result = handler(params)
    this.#commit()
    return structuredClone(result)
  }

  /** 固定電平；傳 null 恢復變動。 */
  holdLevels(levels: StillLevels | null) {
    this.#still = levels
    this.#sendMeters()
  }

  // ---- 狀態 ----

  /** 算出由其他欄位決定的內容。 */
  #derive() {
    const { groups, faders, pads, plugins, commands } = this.#state
    const hiddenLast = (ids: string[], items: Record<string, { hidden: boolean }>) => [
      ...ids.filter((id) => !items[id].hidden),
      ...ids.filter((id) => items[id].hidden),
    ]
    this.#state.groupOrder = hiddenLast(this.#groupOrder, groups)
    for (const group of Object.values(groups)) {
      const order = hiddenLast(this.#order.get(group.id)!, faders)
      const shown = order.filter((id) => !faders[id].hidden).map((id) => ({ id, lockedSlot: faders[id].slot }))
      group.faders = [...arrange(shown).map(({ id }) => id), ...order.slice(shown.length)]
      group.online = plugins[group.plugin].state === 'connected'
      const members = group.faders.map((id) => faders[id])
      const soloing = members.some((fader) => fader.solo)
      for (const fader of members) {
        fader.enabled = group.online && fader.availability !== 'absent'
        fader.silent =
          fader.mute === true || (!fader.master && (faders[group.id].mute === true || (soloing && !fader.solo)))
        fader.range = { min: '-inf', max: group.plugin === 'windows' || this.scenario.limited ? 0 : 12 }
      }
    }
    for (const option of Object.values(this.#state.options)) option.enabled = plugins[option.plugin].state === 'connected'
    for (const command of Object.values(commands)) command.enabled = plugins[command.plugin].state === 'connected'
    for (const pad of Object.values(pads)) {
      pad.armed = this.#armed === pad.id
      pad.lamp = this.#lampOf(pad)
      if (pad.mode === 'multi') pad.current = this.#currentOption(pad)
      const actions = pad.mode === 'multi' ? pad.options.flatMap((option) => option.actions) : pad.actions
      const targets = [...this.#plan(actions).keys()]
      const usable = targets.some((id) => faders[id].enabled)
      pad.enabled = actions.some((action) => action.type === 'command' && commands[action.command].enabled) || usable
    }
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
    this.#handlers?.changed(structuredClone({ rev: this.#state.rev, state }))
  }

  #later(ms: number, run: () => void) {
    return setTimeout(() => {
      run()
      this.#commit()
    }, ms)
  }

  #sendMeters() {
    if (!this.#handlers || this.#meterIds.length === 0) return
    const levels = this.#still ? null : this.#levels.read(this.#state, this.scenario.hot ? HOT_BOOST : 0)
    const view = new DataView(new ArrayBuffer(4 + this.#meterIds.length * 8))
    view.setUint32(0, this.#meterVersion, true)
    this.#meterIds.forEach((id, index) => {
      const [left, right] = (this.#still ? this.#still[id] : levels?.get(id)) ?? [-Infinity, -Infinity]
      view.setFloat32(4 + index * 8, left, true)
      view.setFloat32(8 + index * 8, right, true)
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

  /** 算出動作的目標值，後面的動作蓋過前面的。 */
  #plan(actions: Action[]): Plan {
    const plan: Plan = new Map()
    const { faders } = this.#state
    for (const action of actions) {
      if (!('target' in action)) continue
      const { target } = action
      const ids = Object.values(faders)
        .filter((fader) => {
          if (target.type === 'faders') return target.ids.includes(fader.id)
          if (target.type === 'masters') return fader.master
          if (target.type === 'identity') return fader.identity === target.id
          return fader.plugin === 'matrix' && fader.routes.some((route) => route.source === target.id)
        })
        .map((fader) => fader.id)
      for (const id of ids) {
        const goal = plan.get(id) ?? {}
        if (action.type === 'mute') goal.mute = action.value === 'toggle' ? !faders[id].mute : action.value === 'on'
        if (action.type === 'volume') goal.db = action.db
        plan.set(id, goal)
      }
    }
    return plan
  }

  /** 逐項比對能操作的推桿，回傳 [項目數, 符合數]。 */
  #matches(plan: Plan): [total: number, matched: number] {
    let [total, matched] = [0, 0]
    for (const [id, goal] of plan) {
      const fader = this.#state.faders[id]
      if (!fader?.enabled) continue
      for (const key of ['db', 'mute'] as const) {
        if (goal[key] === undefined) continue
        total++
        if (fader[key] === goal[key]) matched++
      }
    }
    return [total, matched]
  }

  #assign(plan: Plan) {
    for (const [id, goal] of plan) if (this.#state.faders[id]?.enabled) Object.assign(this.#state.faders[id], goal)
  }

  #lampOf(pad: Pad): Pad['lamp'] {
    if (pad.mode === 'tap' || pad.mode === 'multi') return 'none'
    if (this.scenario.padFails && pad.id === 'micall') return 'half'
    const engaged = this.#engaged.get(pad.id)
    if (pad.mode === 'hold' && !engaged) return 'off'
    const [total, matched] = this.#matches(engaged?.to ?? this.#plan(pad.actions))
    if (total > 0 && matched === total) return 'on'
    return engaged && matched > 0 ? 'half' : 'off'
  }

  #currentOption(pad: Pad): number | null {
    const index = pad.options.findIndex((option) => {
      const [total, matched] = this.#matches(this.#plan(option.actions))
      return total > 0 && total === matched
    })
    return index < 0 ? null : index
  }

  #engage(pad: Pad) {
    const to = this.#plan(pad.actions)
    const from: Plan = new Map()
    for (const [id, goal] of to) {
      const { db, mute } = this.#state.faders[id]
      from.set(id, { ...(goal.db !== undefined && { db: db! }), ...(goal.mute !== undefined && { mute: mute! }) })
    }
    this.#engaged.set(pad.id, { from, to })
    this.#assign(to)
  }

  #disengage(id: string) {
    const engaged = this.#engaged.get(id)
    this.#engaged.delete(id)
    if (!engaged) return
    for (const [faderId, goal] of engaged.from) {
      const fader = this.#state.faders[faderId]
      const applied = engaged.to.get(faderId)!
      // 使用者自己動過的推桿不還原
      if (goal.db !== undefined && fader.db === applied.db) fader.db = goal.db
      if (goal.mute !== undefined && fader.mute === applied.mute) fader.mute = goal.mute
    }
  }

  /** 等待再按一次；時間到就取消。 */
  #arm(id: string) {
    this.#armed = id
    clearTimeout(this.#armTimer)
    this.#armTimer = this.#later(CONFIRM_MS, () => (this.#armed = null))
  }

  #press(pad: Pad): Pressed {
    if (this.scenario.padFails && pad.id === 'micall') this.fail(false)
    if (pad.confirm && this.#armed !== pad.id) {
      this.#arm(pad.id)
      return { status: 'confirm' }
    }
    clearTimeout(this.#armTimer)
    this.#armed = null
    if (pad.mode === 'toggle') {
      if (this.#engaged.has(pad.id)) this.#disengage(pad.id)
      else if (pad.lamp === 'on') {
        for (const [id, goal] of this.#plan(pad.actions)) {
          if (goal.mute !== undefined) this.#state.faders[id].mute = !goal.mute
        }
      } else this.#engage(pad)
    } else if (pad.mode === 'hold') this.#engage(pad)
    else {
      this.#assign(this.#plan(pad.actions))
      if (pad.actions.some((action) => action.type === 'command')) this.#restart()
    }
    return { status: 'done' }
  }

  #restart() {
    const { matrix } = this.#state.plugins
    matrix.state = 'restarting'
    this.#later(RESTART_MS, () => {
      if (matrix.state === 'restarting') matrix.state = this.scenario.offline ? 'offline' : 'connected'
    })
  }

  // ---- 訊息 ----

  #post(message: Pick<Message, 'kind' | 'level' | 'title'> & Partial<Message>): string {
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
      if (this.#armed !== message.id) {
        this.#arm(message.id)
        return { status: 'confirm' }
      }
      this.setLimited(false)
      return { status: 'done' }
    }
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

  /** 已經使用這條路由的推桿；同一條路由不能有兩支。 */
  #routeUser(group: string, { source, channels }: Route, own?: string): string | null {
    const all = allPairs(this.#state.sources.find(({ id }) => id === source)!.channels.map(({ id }) => id), ['L', 'R'])
    const pairs = (route: Route['channels']) => (route.length > 0 ? route : all)
    const user = Object.values(this.#state.faders).find(
      (fader) =>
        fader.group === group &&
        fader.id !== own &&
        fader.routes.some((route) => route.source === source && overlap(pairs(route.channels), pairs(channels))),
    )
    return user?.id ?? null
  }

  #routed = (group: string, source: string) =>
    !UNROUTED.some(([toGroup, fromSource]) => toGroup === group && fromSource === source)

  #sourceNames = (routes: Route[]) => routes.map(({ source }) => SOURCES[source as SourceId].name)

  #proposalItems(): Message['items'] {
    const name = { key: 'name.fader', args: { fader: 'Chat', group: '虛擬麥克風' } }
    return [
      {
        title: { key: 'change.pad.add', args: { pad: padText('meeting', this.#locale) } },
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

  setPluginState(id: PluginId, state: Plugin['state']) {
    this.#scene(() => (this.#state.plugins[id].state = state))
  }

  setWindows(on: boolean) {
    this.#scene(() => {
      this.scenario.windows = on
      const { plugins, groups, faders, options } = this.#state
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
      for (const items of [groups, faders, options]) {
        for (const id in items) if (items[id].plugin === 'windows') delete items[id]
      }
      this.#groupOrder = this.#groupOrder.filter((id) => id in groups)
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

  propose() {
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
        items: this.#proposalItems(),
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

  setIcon(id: string, name: string) {
    this.#scene(() => (this.#state.faders[id].icon = { builtin: name }))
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
      this.#meterIds = []
      return {}
    },
    'meters.subscribe': ({ faders, sources = [] }) => {
      this.#meterIds = [...faders, ...sources]
      this.#meterVersion++
      return {
        version: this.#meterVersion,
        columns: this.#meterIds.flatMap((id) => [0, 1].map((channel) => ({ id, channel }))),
      }
    },
    'plugin.texts': ({ plugin, language }) => ({ texts: pluginTexts(plugin, language) }),
    'plugin.icon': ({ icon }) => ({ type: 'image/svg+xml', data: btoa(appIcon(icon)) }),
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
    'route.probe': ({ routes }) => ({
      results: routes.map(({ group, source, channels = [] }) => ({
        exists: this.#routed(group, source),
        usedBy: this.#routeUser(group, { source, channels }),
      })),
    }),
    'fader.add': ({ group, routes, name }) => {
      const user = routes.map((route) => this.#routeUser(group, route)).find((id) => id !== null)
      if (user) throw new ApiError('conflict', user)
      const id = `f${100 + this.#nextId++}`
      const isNew = routes.some(({ source }) => !this.#routed(group, source))
      this.#state.faders[id] = createFader(id, group, 'matrix', routes[0].source as SourceId, 0, {
        name: name ?? null,
        defaultNames: this.#sourceNames(routes),
        routes,
        mute: isNew,
      })
      this.#joinGroup(group, id)
      return { id }
    },
    'fader.update': ({ id, hidden, locked, routes, name, color, icon, title }) => {
      const { faders } = this.#state
      const fader = faders[id]
      if (!fader) throw new ApiError('notFound', id)
      if (routes) {
        const user = routes.map((route) => this.#routeUser(fader.group, route, id)).find((other) => other !== null)
        if (user) throw new ApiError('conflict', user)
        Object.assign(fader, { routes, defaultNames: this.#sourceNames(routes), bound: routes.length > 0 })
      }
      if (name !== undefined) fader.name = name?.trim() || null
      if (color !== undefined) fader.color = color ?? (fader.master ? '#dfe6f2' : '#35e0c2')
      if (icon !== undefined) fader.icon = icon === null ? this.#originalIcon(fader) : { builtin: icon }
      if (title !== undefined) fader.title = title
      if (locked !== undefined) {
        const { faders: shown } = this.#state.groups[fader.group]
        // 先存下畫面上的順序，鎖定後其他推桿才不會移動
        this.#order.set(fader.group, [...shown])
        fader.slot = locked ? shown.indexOf(id) : null
      }
      if (hidden !== undefined) {
        const { identity } = fader
        for (const twin of Object.values(faders)) {
          if (twin !== fader && (identity === null || twin.identity !== identity)) continue
          Object.assign(twin, { hidden, solo: false })
        }
      }
      return {}
    },
    'fader.remove': ({ id }) => {
      if (!this.#state.faders[id]?.removable) throw new ApiError('unsupported', id)
      return this.#undoable(this.#removeFader(id))
    },
    'group.update': ({ id, name, hidden }) => {
      const group = this.#state.groups[id]
      if (name !== undefined) group.name = name?.trim() || null
      if (hidden !== undefined) {
        group.hidden = hidden
        for (const member of group.faders) this.#state.faders[member].solo = false
      }
      return {}
    },
    'changes.undo': ({ undo }) => {
      const restore = this.#undo.get(undo)
      if (!restore) throw new ApiError('notFound', undo)
      this.#undo.delete(undo)
      restore()
      return {}
    },
    'pad.press': ({ id }) => {
      const pad = this.#pad(id)
      if (pad.mode === 'multi' && pad.pick === 'menu') throw new ApiError('invalidParams', id)
      return this.#press(pad)
    },
    'pad.release': ({ id }) => {
      this.#disengage(id)
      return {}
    },
    'pad.choose': ({ id, option }) => {
      this.#assign(this.#plan(this.#pad(id).options[option].actions))
      return { status: 'done' }
    },
    'option.set': ({ id, item }) => {
      const option = this.#state.options[id]
      if (!option) throw new ApiError('notFound', id)
      if (option.moves) this.#moveApp(option.targets[0], id, item)
      else option.value = item
      return { status: 'done' }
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
    'settings.update': (change) => {
      const { settings } = this.#state
      const { directions, heights, image, ...rest } = change
      Object.assign(settings, rest)
      Object.assign(settings.directions, directions)
      Object.assign(settings.heights, heights)
      Object.assign(settings.image, image)
      if (change.soloButton === false) for (const fader of Object.values(this.#state.faders)) fader.solo = false
      if (change.language) this.#translatePads()
      return {}
    },
  }

  /** 程式用插件提供的圖示，其他的沒有預設圖示。 */
  #originalIcon = ({ plugin, identity }: Fader) =>
    plugin === 'windows' && identity !== null ? { plugin, id: identity } : null

  #translatePads() {
    for (const pad of Object.values(this.#state.pads)) {
      pad.text = padText(pad.id, this.#locale)
    }
  }

  /** 把程式移到別的裝置；自行指定輸出的程式移不動。 */
  #moveApp(id: string, optionId: string, item: string) {
    const { faders, groups, options } = this.#state
    const option = options[optionId]
    const app = faders[id]
    option.pending = true
    this.#later(MOVE_MS, () => {
      if (faders[id] !== app) return
      option.pending = false
      if (app.identity === 'Discord') {
        this.#post({
          kind: 'option.failed',
          level: 'info',
          title: { key: 'option.failed', args: { option: say('windows', 'output') } },
          body: say('windows', 'ownOutput', { app: 'Discord' }),
          attention: true,
        })
        return
      }
      option.value = item
      const target = item === 'follow' ? options['windows/default'].value! : item
      const twin = groups[target].faders.some((other) => other !== id && faders[other].identity === app.identity)
      if (target === app.group || twin) return
      const order = this.#order.get(app.group)!
      order.splice(order.indexOf(id), 1)
      this.#joinGroup(target, id)
      app.group = target
    })
  }
}
