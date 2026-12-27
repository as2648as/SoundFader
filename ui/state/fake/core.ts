/** 假的核心：照控制接口回應，規則只做到能讓畫面走到每種狀態。 */
import { systemLocale, type Locale } from '../../i18n/index.svelte.ts'
import {
  ApiError,
  type Action,
  type Changed,
  type Connection,
  type ConnectionHandlers,
  type Db,
  type ErrorCode,
  type Fader,
  type Message,
  type Method,
  type Pad,
  type Params,
  type Plugin,
  type Pressed,
  type Result,
  type Say,
  type Settings,
  type Snapshot,
} from '../api.ts'
import {
  DEFAULT_SETTINGS,
  appIcon,
  defaultPads,
  fader as createFader,
  matrixSection,
  meetingPad,
  padText,
  plugin,
  pluginTexts,
  say,
  talkPad,
  windowsOptions,
  windowsSection,
  type PluginId,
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
  /** 選資料夾視窗的答案：插件名稱、取消，或不能加入的原因。 */
  chosenPlugin: string | null | ErrorCode = null
  /** 選檔視窗的答案：檔名、取消，或打不開。 */
  chosenImage: string | null | Error = null
  #captured = new Map<string, Plan>()
  /** 刪除後可以復原的內容。 */
  #undos = new Map<string, () => void>()
  #armed: string | null = null
  #armTimer: ReturnType<typeof setTimeout> | undefined
  #nextId = 1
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
      sources: [],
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

  /** 停用的插件不列在畫面上。 */
  #listEnabled() {
    const { groups, plugins } = this.#state
    this.#state.groupOrder = Object.keys(groups).filter((id) => plugins[groups[id].plugin].enabled)
  }

  /** 算出由其他欄位決定的內容。 */
  #derive() {
    const { groups, faders, pads, plugins, commands } = this.#state
    for (const group of Object.values(groups)) {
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
    const group = this.#state.groups[fader.group]
    group.faders = group.faders.filter((other) => other !== id)
    delete this.#state.faders[id]
  }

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
    const { vmic } = this.#state.groups
    vmic.faders = [...vmic.faders.slice(0, -1), 'ai', 'vmic']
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
        for (const group of section.groups) groups[group.id] = group
        for (const fader of section.faders) faders[fader.id] = fader
        for (const option of windowsOptions(section)) options[option.id] = option
        this.#state.groupOrder.push(...section.groups.map((group) => group.id))
        return
      }
      this.scenario.unplugged = false
      delete plugins.windows
      for (const items of [groups, faders, options]) {
        for (const id in items) if (items[id].plugin === 'windows') delete items[id]
      }
      this.#state.groupOrder = this.#state.groupOrder.filter((id) => id in groups)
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

  /** 加上平常跟著 `follows` 的選項，例如預設通訊裝置。 */
  addFollower(follows: string, name: string, shortName: string) {
    this.#scene(() => {
      const { options } = this.#state
      options['windows/follower'] = { ...structuredClone(options[follows]), id: 'windows/follower', name, shortName, follows }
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

  /** 記住目前的音量與靜音；正式程式由編輯版面建立。 */
  addScene(name: string) {
    this.#scene(() => {
      const id = `s${this.#nextId++}`
      const values = Object.values(this.#state.faders).map(({ id, db, mute }) => [id, { db: db!, mute: mute! }] as const)
      this.#captured.set(id, new Map(values))
      this.#state.scenes = [...this.#state.scenes, { id, name }]
    })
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

  /** 重新顯示所有隱藏的項目；編輯版面完成前的替代做法。 */
  showAll() {
    this.#scene(() => {
      for (const group of Object.values(this.#state.groups)) group.hidden = false
      for (const fader of Object.values(this.#state.faders)) fader.hidden = false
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
    'meters.subscribe': ({ faders }) => {
      this.#meterIds = faders
      this.#meterVersion++
      return {
        version: this.#meterVersion,
        columns: faders.flatMap((id) => [0, 1].map((channel) => ({ id, channel }))),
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
    'fader.update': ({ id, hidden }) => {
      const { faders } = this.#state
      const { identity } = faders[id]
      for (const fader of Object.values(faders)) {
        if (hidden === undefined || (fader.id !== id && (identity === null || fader.identity !== identity))) continue
        fader.hidden = hidden
        fader.solo = false
      }
      return {}
    },
    'group.update': ({ id, hidden }) => {
      const group = this.#state.groups[id]
      if (hidden !== undefined) group.hidden = hidden
      for (const member of group.faders) this.#state.faders[member].solo = false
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
    'image.choose': () => {
      const { chosenImage: name } = this
      if (name instanceof Error) throw new ApiError('failed', name.message)
      if (name !== null) this.#state.settings.image = { ...structuredClone(DEFAULT_SETTINGS.image), name }
      return { name }
    },
    'scene.apply': ({ id }) => {
      this.#assign(this.#captured.get(id)!)
      return {}
    },
    'scene.update': ({ id, name }) => {
      this.#state.scenes = this.#state.scenes.map((scene) => (scene.id === id ? { id, name } : scene))
      return {}
    },
    'scene.remove': ({ id }) => {
      const { scenes } = this.#state
      const undo = `u${this.#nextId++}`
      this.#undos.set(undo, () => (this.#state.scenes = scenes))
      this.#state.scenes = scenes.filter((scene) => scene.id !== id)
      return { undo }
    },
    'changes.undo': ({ undo }) => {
      this.#undos.get(undo)!()
      return {}
    },
    'plugin.enable': ({ id }) => {
      Object.assign(this.#state.plugins[id], { enabled: true, state: 'connected' })
      this.#listEnabled()
      return {}
    },
    'plugin.disable': ({ id }) => {
      Object.assign(this.#state.plugins[id], { enabled: false, state: 'disabled' })
      this.#listEnabled()
      return {}
    },
    'plugin.restart': ({ id }) => {
      this.#state.plugins[id].state = 'connected'
      return {}
    },
    'plugin.add': () => {
      const chosen = this.chosenPlugin
      if (chosen === 'conflict' || chosen === 'invalidParams' || chosen === 'unsupported') throw new ApiError(chosen, '')
      if (chosen === null) return { id: null }
      const base = { ...plugin('matrix'), sampleRate: null, bufferSize: null }
      this.#state.plugins.external = { ...base, id: 'external', name: chosen, builtin: false, enabled: false, state: 'disabled' }
      return { id: 'external' }
    },
    'plugin.remove': ({ id }) => {
      delete this.#state.plugins[id]
      return {}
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
      groups[app.group].faders = groups[app.group].faders.filter((other) => other !== id)
      groups[target].faders.splice(-1, 0, id)
      app.group = target
    })
  }
}
