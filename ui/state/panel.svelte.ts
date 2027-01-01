import { groupOf, masterOf } from './master.ts'
import { SvelteMap } from 'svelte/reactivity'
import { locale, systemLocale, t } from '../i18n/index.svelte.ts'
import type { Action, Json, Layout, Option as LayoutOption, OptionValue } from '../layout-plugins/api.ts'
import type { ChipPart, ReadyView } from '../layout-plugins/view.ts'
import { FALLBACK_STYLE, styleWith } from '../components/fader/fallback.ts'
import { accepts, checkShared, nearest, optionsOf, runLook, shownActions, textOf, type Picked } from '../layout/arranging.ts'
import { FALLBACK_LAYOUT, fallbackOptions } from '../layout/fallback.ts'
import { DEFAULT_MAX_DB, MIN_DB, Scale } from '../layout/fader.ts'
import { splitFaders } from '../layout/group-faders.ts'
import { lanes } from '../layout/lanes.ts'
import { shortNames } from '../layout/names.ts'
import { rearrange } from '../layout/order.ts'
import { SIZES, type SizeName } from '../layout/sizes.ts'
import type { ReadyStyle } from '../style-plugins/api.ts'
import type { Widget } from '../widget-plugins/api.ts'
import { aiMarks, type AiMarks } from './ai-marks.ts'
import {
  changeBackground,
  EDITS,
  hasDevice,
  type ApiIcon,
  type Changed,
  type Collections,
  type Connection,
  type Db,
  type Fader,
  type Fn,
  type Group,
  type Guide,
  type Jump,
  type Message,
  type Method,
  type Option,
  type OptionItem,
  type Pad,
  type PadPressed,
  type Params,
  type Path,
  type Plugin,
  type Pressed,
  type Remembered,
  type Say,
  type Section,
  type Settings,
  type SettingsChange,
  type Snapshot,
} from './api.ts'
import { Editor } from './editor.svelte.ts'
import { Icons } from './icons.svelte.ts'
import { MeterBoard } from './meters.ts'
import { Modules, type ImportModule } from './modules.svelte.ts'
import { functionAt } from './pad-rules.ts'
import { PadTexts } from './pad-texts.ts'
import { Styles } from './styles.svelte.ts'
import { Texts } from './texts.svelte.ts'
import type {
  ChannelView,
  GroupView,
  Icon,
  LampView,
  MenuItem,
  MenuPage,
  MenuView,
  MessageView,
  PadView,
  StyleEvents,
  StyleField,
  TitleStyle,
  WidgetView,
} from './view.ts'

const COLLECTIONS = ['plugins', 'groups', 'faders', 'pads', 'options', 'switches', 'commands', 'messages'] as const

/** 右鍵選單的項目代號；選項的項目另外加上選項的識別碼。 */
const MENU = {
  mute: 'mute',
  solo: 'solo',
  fold: 'fold',
  foldOthers: 'foldOthers',
  unfoldAll: 'unfoldAll',
  hide: 'hide',
  option: 'option',
  command: 'command',
  choices: 'choices',
  listed: 'listed',
  checklist: 'checklist',
  find: 'find',
  act: 'act',
} as const

const fromDb = (db: Db) => (db === '-inf' ? -Infinity : db)
const toDb = (db: number): Db => (db <= MIN_DB ? '-inf' : db)

export interface PanelOptions {
  connection: Connection
  /** 系統語言，設定為「跟隨系統」時使用。 */
  languages: readonly string[]
  /** 安排在下一個畫面更新時執行；拖曳時每個畫面最多送一次。 */
  nextFrame: (run: () => void) => void
  now: () => number
  /** 取得插件在畫面裡執行的檔案。 */
  importModule: ImportModule
  /** 排法是哪一項設定；沒寫時是主畫面的。 */
  layoutSetting?: 'layout' | 'flyout'
}

/** 插件回報的摘要也是小工具，代號固定是這個；插件有自己的同代號時以它為準。 */
const SUMMARY_WIDGET = 'summary'

/** 排法、樣式或小工具屬於哪個插件。 */
const ownerOf = (item: string) => item.split('/')[0]

interface Sending {
  /** 還沒送出的最新數值。 */
  next: number | null
  scheduled: boolean
  inFlight: number
}

/** 面板的狀態：保存核心送來的快照與變更，整理成元件要顯示的內容，並送出操作。 */
export class Panel {
  readonly meters = new MeterBoard()
  readonly editor: Editor
  readonly padTexts: PadTexts
  /** 排法挑選的推桿；沒有列出的群組用預設的。 */
  picked = $state.raw<Picked>({})
  /** 由主畫面執行排法的動作；排法不處理時回傳 false。沒有顯示主畫面時是 null。 */
  actOnLayout: ((action: Action) => boolean) | null = null
  /** 自己畫的排法宣告的動作現在有沒有作用；沒有顯示這種排法時是 null。 */
  canActOnLayout: ((key: string, id: string) => boolean) | null = null
  /** 請自己畫的排法讓這支推桿出現在畫面上；做不到時回傳 false。沒有顯示這種排法時是 null。 */
  revealOnLayout: ((id: string) => boolean) | null = null
  /** 在其他程式中按了快捷鍵，要由畫面執行這個功能；`opens` 是同時叫出了視窗。 */
  onshortcut: ((id: string, opens: boolean) => void) | null = null
  /** 選的排法出錯，或顯示不了要跳到的推桿，先用備用的代替；再選一次排法時重試。 */
  #unusable = $state.raw<Layout | null>(null)
  /** 剛才排不出來、已經改用備用的排法；使用者關掉提示後是 null。 */
  failedLayout = $state.raw<Layout | null>(null)
  /** 剛才不能使用、已經換掉的樣式；使用者關掉提示後是 null。 */
  failedStyle = $state.raw<ReadyStyle | null>(null)
  #options: PanelOptions
  #layoutSetting: 'layout' | 'flyout'
  #texts: Texts
  #icons: Icons
  #modules: Modules
  #styles: Styles
  #snapshot = $state.raw<Snapshot | null>(null)
  /** 使用者正在調整的音量，核心確認前先顯示這個值。 */
  #levels = new SvelteMap<string, number>()
  #sending = new Map<string, Sending>()
  #failures = new SvelteMap<string, number>()
  #selected = $state<string | null>(null)
  #toast = $state<string | null>(null)
  /** 正在顯示使用教學。 */
  touring = $state(false)
  /** 全部推桿共用的刻度。 */
  scale = $state.raw(new Scale(DEFAULT_MAX_DB))
  /** 正在拖曳調整、還沒存檔的大小。 */
  /** 調整中、還沒存的設定；畫面先照它顯示。 */
  #previewing = $state.raw<SettingsChange | null>(null)
  /** 教學暫時切換的輸出，使用者自己切換後就以選的為準。 */
  #group = $state<string | null>(null)
  /** 訊息視窗開著時不另外跳出訊息，新訊息也直接算看過。 */
  #reading = false

  constructor(options: PanelOptions) {
    this.#options = options
    this.#layoutSetting = options.layoutSetting ?? 'layout'
    this.#texts = new Texts(options.connection)
    this.#icons = new Icons(options.connection)
    this.#modules = new Modules(options.importModule, this.#request)
    this.#styles = new Styles(() => this.styles, FALLBACK_STYLE)
    this.padTexts = new PadTexts({
      data: () => this.#data,
      say: this.#texts.say,
      channelName: this.#channelName,
      groupName: this.#groupName,
    })
    this.editor = new Editor({
      data: () => this.#data,
      request: this.#request,
      say: this.#texts.say,
      icons: this.#icons,
      padTexts: this.padTexts,
      channelName: this.#channelName,
      styleField: (own) => this.styleField(own),
      titleStyle: (fader) => this.#titleStyle(fader),
      groupName: this.#groupName,
      shownGroup: () => this.selectedGroup?.id ?? null,
      showGroup: (id) => this.selectGroup(id),
      unfoldFor: this.#unfoldFor,
      revealChange: this.#revealChange,
      refreshMeters: () => void this.#subscribeMeters(),
    })
  }

  /** 開始接收資料；回傳停止的函式。 */
  start(): () => void {
    const stop = this.#options.connection.listen({
      changed: (change) => this.#apply(change),
      meterTable: (table) => this.meters.setTable(table),
      meters: (frame) => this.meters.receive(frame, this.#options.now()),
      shortcut: ({ id, opens }) => this.onshortcut?.(id, opens),
    })
    void this.#load('state.subscribe')
    return stop
  }

  /** 等待快照時收到的最新變更編號；比快照新的變更無法合併，要再取得一次。 */
  #latestRev = 0

  async #load(method: 'state.subscribe' | 'state.get'): Promise<void> {
    this.#latestRev = 0
    const snapshot = await this.#options.connection.request(method, {})
    const before = this.#snapshot
    this.#replace(snapshot)
    this.#announce(before)
    if (this.#latestRev > snapshot.rev) return this.#load('state.get')
    await this.#subscribeMeters()
  }

  /** 核心的時鐘比 `now` 快多少毫秒；每次收到狀態時更新。 */
  #ahead = 0

  #apply({ rev, ticks, state }: Changed) {
    const current = this.#snapshot
    this.#latestRev = Math.max(this.#latestRev, rev)
    if (!current || rev <= current.rev) return
    if (rev !== current.rev + 1) {
      void this.#load('state.get')
      return
    }
    const next: Snapshot = { ...current, ...state, rev, ticks } as Snapshot
    for (const name of COLLECTIONS) mergeCollection(next, current, name, state[name])
    this.#replace(next)
    if (state.groupOrder || state.groups || state.faders) void this.#subscribeMeters()
    if (state.messages) this.#announce(current)
  }

  #replace(snapshot: Snapshot) {
    const { language, style } = snapshot.settings
    const layout = snapshot.settings[this.#layoutSetting]
    // AI 或別的視窗也可能換排法
    if (this.#snapshot && this.#snapshot.settings[this.#layoutSetting] !== layout) this.#unusable = null
    this.#ahead = snapshot.ticks - this.#options.now()
    this.#snapshot = snapshot
    this.#fitScale()
    this.#modules.sync(Object.values(snapshot.plugins), [ownerOf(layout), ownerOf(style)])
    locale.current = language === 'system' ? systemLocale(this.#options.languages) : language
    for (const { id, name, enabled } of Object.values(snapshot.plugins)) {
      // 停用的插件只有名稱會顯示
      if (enabled || typeof name !== 'string') void this.#texts.load(id)
    }
    for (const { icon } of [snapshot.groups, snapshot.faders, snapshot.options].flatMap((items) => Object.values<{ icon: ApiIcon | null }>(items))) {
      // 插件連線後才問得到；再次開啟時，版面會比插件先準備好
      if (icon && 'plugin' in icon && snapshot.plugins[icon.plugin]?.state === 'connected') {
        void this.#icons.load(icon.plugin, icon.id)
      }
    }
  }

  /** 刻度頂端是沒有隱藏的推桿中最高的上限，和現在顯示哪些無關，切換輸出時 0 dB 才不會移動。 */
  #fitScale() {
    const { groups, faders } = this.#data
    const shown = Object.values(faders).filter((fader) => fader.listed && !fader.hidden && groups[fader.group]?.listed && !groups[fader.group].hidden)
    const { top } = new Scale(Math.max(...shown.map(({ range }) => (range ? fromDb(range.max) : -Infinity))))
    if (top !== this.scale.top) this.scale = new Scale(top)
    this.meters.setScale(this.scale)
  }

  #metersFor: string | null = null
  #visible = true

  /** 看不到畫面時停止更新音量表，插件也不再查詢電平。 */
  setVisible(visible: boolean) {
    if (visible === this.#visible) return
    this.#visible = visible
    // 隱藏後不會有下一個畫面
    if (!visible) this.#flushAll()
    if (visible) {
      if (this.ready) void this.#subscribeMeters()
    } else if (this.#metersFor !== null) {
      this.#metersFor = null
      this.#send(this.#request('meters.unsubscribe', {}))
    }
  }

  async #subscribeMeters() {
    if (!this.#visible) return
    // 分頁要顯示其他輸出的電平與過載，所以訂閱所有看得到的推桿，不只目前的分頁
    const faders = this.#visibleGroups.flatMap((group) => this.#visibleFaders(group).map((fader) => fader.id))
    const sources = [...this.editor.sources]
    const wanted = [...faders, '', ...sources].join('\n')
    if (wanted === this.#metersFor) return
    this.#metersFor = wanted
    this.meters.setTable(
      await this.#options.connection.request('meters.subscribe', { faders, sources, format: 'binary' }),
    )
  }

  /** 送出操作。失敗時核心會用訊息說明，畫面維持核心的實際狀態。 */
  #send(work: Promise<unknown>) {
    work.catch((error) => console.warn('操作沒有完成', error))
  }

  #request: Connection['request'] = (method, params) => {
    const work = this.#options.connection.request(method, params)
    if (EDITS.has(method)) this.editor.follow(work)
    return work
  }

  // ---- 顯示 ----

  get ready() {
    return this.#snapshot !== null
  }

  /** 每個裝置插件都有結果：連不上，或已經列出推桿。 */
  get isListed() {
    return Object.values(this.#data.plugins).every(
      (plugin) => !plugin.enabled || !hasDevice(plugin) || (plugin.state === 'connected' ? plugin.listed : plugin.state !== 'starting'),
    )
  }

  #settings: Settings = $derived(this.#previewing ? changed(this.#data.settings, this.#previewing) : this.#data.settings)

  /** 調整中的設定也算在內。 */
  get settings(): Settings {
    return this.#settings
  }

  get remembered(): Remembered {
    return this.#data.remembered
  }

  hasSeen = (guide: Guide) => this.remembered.seen.includes(guide)

  isFolded = (section: Section) => this.remembered.folded.includes(section)

  /** 依設定頁的順序：內建的固定在前，自行加入的依名稱。 */
  plugins: Plugin[] = $derived.by(() => {
    const nameOf = ({ name }: Plugin) => this.#texts.say(name)
    return Object.values(this.#snapshot?.plugins ?? {}).sort(
      (a, b) =>
        Number(b.builtin) - Number(a.builtin) ||
        a.order - b.order ||
        nameOf(a).localeCompare(nameOf(b), locale.current, { numeric: true }),
    )
  })

  /** 可以選的排法，依插件的順序。 */
  layouts: Layout[] = $derived(this.plugins.flatMap(({ id }) => this.layoutsOf(id)))

  /** 一個插件提供的排法；沒有啟用或還沒載入時是空的。 */
  layoutsOf = (plugin: string) => this.#modules.items(plugin, 'layouts')

  get #wantedLayout() {
    return this.settings[this.#layoutSetting]
  }

  /** 選的排法；插件停用、移除或載入失敗時沒有。 */
  #chosen: Layout | undefined = $derived(this.layouts.find(({ id }) => id === this.#wantedLayout))

  /** 主畫面使用的排法；選的不能用時一律用備用的，設定維持原樣。 */
  layout: Layout = $derived(this.#chosen && this.#chosen !== this.#unusable ? this.#chosen : FALLBACK_LAYOUT)

  /** 目前的排法的選項，已經補上預設值。備用的排法沿用被代替的排法決定的樣子。 */
  layoutOptions: Record<string, OptionValue> = $derived.by(() => {
    const { layoutOptions: saved } = this.settings
    if (this.layout !== FALLBACK_LAYOUT) return optionsOf(this.layout, saved[this.layout.id])
    const replaced = this.#chosen && fallbackOptions(runLook(this.#chosen, optionsOf(this.#chosen, saved[this.#chosen.id])).look)
    return optionsOf(FALLBACK_LAYOUT, { ...replaced, ...saved[FALLBACK_LAYOUT.id] })
  })

  /** 可以改的排法選項；樣式的高度固定時，推桿高度改了也沒有作用，所以不列。 */
  get layoutFields(): LayoutOption[] {
    const { options = [] } = this.layout
    return options.filter((option) => !('measure' in option && option.measure === 'faderHeight') || this.#isStretchy)
  }

  /** 推桿的高度會跟著「推桿高度」改變。 */
  #isStretchy: boolean = $derived.by(() => {
    if (!this.#snapshot) return true
    const horizontal = runLook(this.layout, this.layoutOptions).look.form === 'rows'
    const { size } = styleWith(this.style, 'full').full
    const [auto, fixed] = [null, 100].map(
      (fixed) => size({ master: false, horizontal, place: 'group', iconOnly: false, fixed, titleWidth: 0, soloSpace: true }).natural[1],
    )
    return auto !== fixed
  })

  /** 提供目前的排法的插件名稱；備用的排法沒有。 */
  get layoutSource(): string | null {
    const plugin = this.#data.plugins[ownerOf(this.layout.id)]
    return plugin ? this.say(plugin.name) : null
  }

  /** 排法會依輸出的折疊狀態顯示。 */
  get #folds() {
    const { layout } = this
    return 'arrange' in layout || layout.folds === true
  }

  /** 自己畫的排法不能用了，改用備用的；第一次回傳 true，要告訴使用者。 */
  viewFailed(view: ReadyView, reason: unknown): boolean {
    console.warn(`排法 ${view.id} 發生錯誤`, reason)
    if (this.#unusable === view) return false
    this.#unusable = view
    return true
  }

  /** 主畫面的排法還在載入，這時先不要顯示。 */
  get layoutPending(): boolean {
    return this.#chosen === undefined && this.#modules.isWaiting(ownerOf(this.#wantedLayout), 'layouts')
  }

  /** 可以選的推桿樣式，依插件的順序。 */
  styles: ReadyStyle[] = $derived(this.plugins.flatMap(({ id }) => this.stylesOf(id)))

  /** 一個插件提供的樣式；沒有啟用或還沒載入時是空的。 */
  stylesOf = (plugin: string) => this.#modules.items(plugin, 'styles')

  /** 全部推桿目前的樣式；選的不能用時用備用的，設定維持原樣。 */
  get style(): ReadyStyle {
    return this.#styleFor(null)
  }

  /** 目前的排法使用推桿樣式；自己畫推桿外觀的不用。 */
  get usesStyles(): boolean {
    const { layout } = this
    return 'arrange' in layout || layout.faders !== 'own'
  }

  /** 依序要用哪一種；`own` 是單獨指定的。 */
  #wantedStyles = (own: string | null) => [...(own === null ? [] : [own]), this.settings.style]

  #styleFor = (own: string | null) => this.#styles.pick(this.#wantedStyles(own))

  /** 目前用到的指定；null 是跟著全部推桿。 */
  #ownStyles = $derived(new Set([null, ...Object.values(this.#snapshot?.faders ?? {}).map(({ style }) => style)]))

  /** 編輯一支推桿的樣式需要的內容；`own` 是單獨指定的，null 是用全部推桿的那一種。 */
  styleField = (own: string | null): StyleField => {
    const say = ({ name }: ReadyStyle) => textOf(name, locale.current)
    const used = this.#styleFor(own)
    const chosen = this.styles.find(({ id }) => id === own)
    return {
      styles: this.styles,
      used: used.id,
      unusable: own === null || own === used.id ? null : { name: chosen ? say(chosen) : own, used: say(used) },
      shared: say(this.style),
    }
  }

  /** 每種樣式的選項各記一份，使用同一種樣式的推桿都相同。 */
  #styleOptions = $derived.by(() => {
    const saved = this.#snapshot ? this.settings.styleOptions : {}
    const known = new Map([...this.styles, FALLBACK_STYLE].map((style) => [style, optionsOf(style, saved[style.id])]))
    return (style: ReadyStyle) => known.get(style) ?? optionsOf(style)
  })

  styleOptionsOf = (style: ReadyStyle) => this.#styleOptions(style)

  /** 選的樣式還在載入，這時先不要顯示推桿。 */
  get stylePending(): boolean {
    return [...this.#ownStyles].some((own) => {
      const wanted = this.#wantedStyles(own)
      const found = wanted.indexOf(this.#styleFor(own).id)
      return (found < 0 ? wanted : wanted.slice(0, found)).some((id) => this.#modules.isWaiting(ownerOf(id), 'styles'))
    })
  }

  readonly styleEvents: StyleEvents = {
    // 全部推桿都不再用它，並提示一次
    failed: (style, reason) => {
      // 樣式可能在畫面更新到一半時發生錯誤，等這次更新結束才換，否則同一支推桿會畫兩次
      queueMicrotask(() => {
        if (this.#styles.fail(style, reason)) this.failedStyle = style
      })
    },
  }

  /** 目前的排法存的共用內容；拖曳時是還沒存檔的。 */
  get layoutShared(): Json {
    return this.sharedOf(this.layout.id)
  }

  /** 一種排法存的共用內容。 */
  sharedOf(layout: string): Json {
    const { arrangement } = this.editor
    const changed = arrangement?.layout === layout ? arrangement.shared : undefined
    return (changed === undefined ? this.#data.layoutShared[layout] : changed) ?? null
  }

  get #data(): Snapshot {
    if (!this.#snapshot) throw new Error('還沒收到核心的資料')
    return this.#snapshot
  }

  /** 編輯版面時也列出隱藏的項目，核心已經把它們排在最後。 */
  #isShown = ({ hidden, listed }: Group | Fader) => listed && (!hidden || this.editor.active)

  get #visibleGroups(): Group[] {
    const { groupOrder, groups } = this.#data
    const outputs = this.editor.outputs ?? this.editor.arrangement?.order
    const order = outputs ? rearrange(groupOrder, outputs) : groupOrder
    return order.map((id) => groups[id]).filter((group) => group && this.#isShown(group))
  }

  #visibleFaders(group: Group): Fader[] {
    const { order } = this.editor
    const ids =
      order?.group === group.id
        ? [...order.ids, ...group.faders.filter((id) => !order.ids.includes(id))]
        : group.faders
    return ids
      .map((id) => this.#data.faders[id])
      .filter((fader) => fader && this.#isShown(fader))
  }

  groups: GroupView[] = $derived.by(() => {
    if (!this.#snapshot) return []
    const groups = this.#visibleGroups.map((group) => this.#groupView(group))
    const names = shortNames(groups)
    return groups.map((group, index) => ({ ...group, shortName: names[index] }))
  })

  selectedGroup: GroupView | null = $derived(
    this.groups.find((group) => group.id === this.#group) ??
      this.groups.find((group) => group.id === this.#selected) ??
      this.groups[0] ??
      null,
  )

  selectGroup(id: string) {
    this.#selected = id
    this.#group = null
    this.editor.groupShown(id)
  }

  #groupName = (group: Group) => group.name ?? this.#texts.say(group.defaultName)

  #channelName = (fader: Fader) =>
    fader.name ?? (fader.master ? t('master') : fader.defaultNames.map(this.#texts.say).join(' + '))

  #aiMarks: AiMarks = $derived.by(() =>
    this.#snapshot ? aiMarks(this.#snapshot.messages, this.settings.aiMark) : () => null,
  )

  #groupView(group: Group): Omit<GroupView, 'shortName'> {
    const { faders, plugins } = this.#data
    const options = this.#optionsOf(group.id)
    const { icon } = group
    const channels = this.#visibleFaders(group).map((fader) => this.#channelView(fader))
    return {
      id: group.id,
      name: this.#groupName(group),
      icon: this.#icons.view(icon),
      titleStyle: this.#titleStyle(masterOf(faders, group) ?? { title: null, icon, style: null }),
      source: { id: group.plugin, name: this.#texts.say(plugins[group.plugin].name) },
      online: group.online,
      absent: group.availability === 'absent',
      hidden: group.hidden,
      folded: this.#isFolded(group),
      foldable: this.#canFold(group),
      layoutData: this.#layoutData(group),
      channels,
      hasMaster: group.faders.includes(group.id),
      badges: this.#itemsOf(group)
        .filter(({ option, item }) => option.value === item.id)
        .map(({ option }) => ({
          id: option.id,
          label: this.#texts.say(option.shortName ?? option.name),
          note: t('currentDevice', { name: this.#texts.say(option.name) }),
          symbol: this.optionImage(option),
          accent: option.accent,
        })),
      titleOptions: options
        .filter((option) => option.inTitle)
        .map((option) => {
          const { say } = this.#texts
          const name = say(option.name)
          const item = option.items.find(({ id }) => id === option.value)
          const off = item?.off ?? true
          return {
            id: option.id,
            label: off ? say(option.shortName ?? option.name) : say(item!.shortName ?? item!.name),
            note: `${name}：${item ? say(item.name) : '—'}`,
            symbol: this.optionImage(option),
            off,
          }
        }),
      aiMark: this.#aiMarks('group', group.id) ?? channels.find((channel) => channel.aiMark)?.aiMark ?? null,
    }
  }

  /** 選項的小圖示；插件沒有提供，或還沒取得時是 null。 */
  optionImage = ({ icon }: Option) => this.#icons.image(icon)

  /** 只有總輸出的群組沒有東西可以收起來。編輯版面時看得到的隱藏推桿也算。 */
  #canFold = (group: Group) => this.#visibleFaders(group).some(({ master }) => !master)

  /** 不能折疊的固定是折疊後的樣子；存的狀態不變，之後有其他推桿時照著顯示。 */
  #isFolded(group: Group): boolean {
    if (!this.#canFold(group)) return true
    const { arrangement } = this.editor
    return (arrangement?.layout === this.layout.id ? arrangement.folded?.[group.id] : undefined) ?? group.folded
  }

  #layoutData({ id, layoutData }: Group): Json {
    const { arrangement } = this.editor
    const layout = this.layout.id
    const changed = arrangement?.layout === layout ? arrangement.data : {}
    return (id in changed ? changed[id] : layoutData[layout]) ?? null
  }

  /** 自己的設定優先，其次是樣式的選項；都沒有決定時，有插件圖示的顯示圖示加文字。 */
  #titleStyle = ({ title, icon, style }: Pick<Fader, 'title' | 'icon' | 'style'>): TitleStyle => {
    const { title: shared } = this.#styleOptions(this.#styleFor(style))
    const isChosen = shared === 'text' || shared === 'icon' || shared === 'both'
    return title ?? (isChosen ? shared : icon !== null && 'plugin' in icon ? 'both' : 'text')
  }

  /** 編輯版面時只能選取與移動，所有會改變聲音的操作都沒有作用。 */
  #isOperable = (enabled: boolean) => enabled && !this.editor.active

  #channelView(fader: Fader): ChannelView {
    const adjusting = this.#levels.get(fader.id)
    const style = this.#styleFor(fader.style)
    const db = adjusting ?? (fader.db === null ? null : fromDb(fader.db))
    return {
      id: fader.id,
      isMaster: fader.master,
      title: this.#channelName(fader),
      icon: this.#icons.view(fader.icon),
      iconIsDefault: this.#icons.isDefault(fader.icon),
      titleStyle: this.#titleStyle(fader),
      color: fader.color,
      style,
      styleOptions: this.#styleOptions(style),
      db,
      // 還沒送達的音量，軟體的文字仍是上一個
      levelNote: adjusting === undefined && fader.display !== null ? this.#texts.say(fader.display) : '',
      maxDb: fader.range ? fromDb(fader.range.max) : 0,
      scale: this.scale,
      lanes: lanes(fader.channels),
      muted: fader.mute,
      soloed: fader.solo,
      silent: fader.silent,
      enabled: fader.enabled,
      operable: this.#isOperable(fader.enabled),
      idle: fader.availability === 'idle',
      pending: this.#optionsOf(fader.id).some((option) => option.pending),
      missing: fader.availability === 'absent' ? 'removed' : fader.availability === 'unlinked' ? 'unlinked' : null,
      hidden: fader.hidden,
      locked: fader.slot !== null,
      aiMark: this.#aiMarks('fader', fader.id),
    }
  }

  pads: PadView[] = $derived.by(() => Object.values(this.#snapshot?.pads ?? {}).map((pad) => this.#padView(pad)))

  #padView(pad: Pad): PadView {
    const { function: fn, menu, wait } = pad
    const shown = functionAt(fn, menu ?? [])
    const options = shown?.type === 'choose' ? shown.choices.map(({ name }) => this.padTexts.choice(name)) : []
    const second = pad.label !== null
      ? { text: this.#texts.say(pad.label), dim: false }
      : fn.type !== 'choose' || menu?.length
        ? null
        : pad.current === null
          ? { text: t('customOption'), dim: true }
          : { text: options[pad.current] ?? '', dim: false }
    return {
      id: pad.id,
      x: pad.x,
      y: pad.y,
      w: pad.w,
      h: pad.h,
      text: pad.text.trim() || t('name.untitled'),
      fontSize: pad.style.size,
      bold: pad.style.bold,
      italic: pad.style.italic,
      align: pad.style.align,
      color: pad.style.color,
      background: pad.style.background,
      // 只是開著選單時還沒有做任何事，不亮燈
      lamp: menu?.length === 0 ? 'none' : pad.lamp,
      mutes: pad.mutes,
      armed: pad.armed,
      enabled: pad.enabled,
      operable: this.#isOperable(pad.enabled),
      failures: this.#failures.get(pad.id) ?? 0,
      options,
      current: pad.current,
      menu,
      opensMenu: pad.needs.menu || menu !== null,
      second,
      wait: wait && { seconds: wait.seconds, ends: wait.ends - this.#ahead },
      broken: pad.problems.length > 0,
      keys: pad.shortcut?.keys ?? null,
      aiMark: this.#aiMarks('pad', pad.id),
    }
  }

  lamps: LampView[] = $derived.by(() =>
    Object.values(this.#snapshot?.plugins ?? {})
      .filter((plugin) => plugin.enabled && plugin.state !== 'disabled' && hasDevice(plugin))
      .map((plugin) => this.#lampView(plugin)),
  )

  #lampView(plugin: Plugin): LampView {
    const { id } = plugin
    const name = this.#texts.say(plugin.name)
    const lamp = (state: LampView['state'], label: string, detail = '') => ({ id, name, state, label, detail })
    switch (plugin.state) {
      case 'offline':
        return lamp('offline', t('offline', { name }))
      case 'starting':
        return lamp('waiting', t('starting', { name }))
      case 'restarting':
        return lamp('waiting', t('restarting', { name }))
      case 'failed':
      case 'incompatible':
        return lamp('bad', t(`plugin.${plugin.state}`, { plugin: name }), t(`plugin.${plugin.state}.body`))
      default: {
        const notice = plugin.warning
          ? Object.values(this.#data.messages).find(
              ({ kind, level, title }) =>
                kind === 'plugin.notice' && level === 'warning' && typeof title !== 'string' && 'key' in title && title.plugin === id,
            )
          : undefined
        if (!notice) return lamp('ok', t('connected', { name }))
        const { title, body, items } = this.#messageView(notice)
        const lines = [body, ...items.map((item) => [item.title, item.body].filter(Boolean).join('：'))]
        return lamp('warning', title, lines.filter(Boolean).join('\n'))
      }
    }
  }

  // ---- 小工具 ----

  /** 出錯、先不顯示的小工具。 */
  #brokenWidgets = $state.raw<ReadonlySet<Widget>>(new Set())
  /** 剛才出錯的小工具；使用者關掉提示後是 null。 */
  failedWidget = $state.raw<Widget | null>(null)

  /** 狀態列可以顯示的小工具，依插件的順序。 */
  widgets: WidgetView[] = $derived(this.plugins.flatMap((plugin) => this.#widgetsOf(plugin)))

  #widgetsOf({ id: plugin, name, enabled, summary }: Plugin): WidgetView[] {
    const { say } = this.#texts
    const source = say(name)
    /** 使用者的選擇優先，沒選過的看插件的預設。 */
    const isShown = (id: string, hidden = false) => this.settings.widgets[id] ?? !hidden
    const own = this.#modules.items(plugin, 'widgets').map((module) => ({
      id: module.id,
      name: textOf(module.name, locale.current),
      source,
      shown: isShown(module.id, module.hidden) && !this.#brokenWidgets.has(module),
      module,
    }))
    const id = `${plugin}/${SUMMARY_WIDGET}`
    if (!enabled || !summary || own.some((widget) => widget.id === id)) return own
    const label = say(summary.name)
    const chip: ChipPart = {
      icon: summary.icon ?? undefined,
      text: say(summary.value),
      tip: summary.note === null ? `${source}：${label}` : say(summary.note),
      action: summary.action ?? undefined,
    }
    return [...own, { id, name: label, source, shown: isShown(id, summary.hidden), chip }]
  }

  widgetsOf = (plugin: string) => this.widgets.filter(({ id }) => ownerOf(id) === plugin)

  widgetOptionsOf = (widget: Widget) => optionsOf(widget, this.settings.widgetOptions[widget.id])

  setWidgetShown = (id: string, shown: boolean) => {
    this.#brokenWidgets = new Set([...this.#brokenWidgets].filter((widget) => widget.id !== id))
    this.updateSettings({ widgets: { [id]: shown } })
  }

  /** 小工具不能用了，先不顯示並提示一次。 */
  widgetFailed(widget: Widget, reason: unknown) {
    console.warn(`小工具 ${widget.id} 發生錯誤`, reason)
    if (this.#brokenWidgets.has(widget)) return
    this.#brokenWidgets = new Set([...this.#brokenWidgets, widget])
    this.failedWidget = widget
  }

  // ---- 操作 ----

  updateSettings(change: SettingsChange | null) {
    this.#previewing = null
    if (!change) return
    const { settings } = this.#data
    if (change[this.#layoutSetting] !== undefined) this.#unusable = null
    const isSame = (kind: 'layout' | 'style') => change[kind] === undefined || change[kind] === settings[kind]
    // 換排法或樣式時由核心決定沿用哪些選項，等它回覆才不會先閃過預設的樣子
    if (!isSame('layout') || !isSame('style')) return this.#send(this.#request('settings.update', change))
    // 先套用再送出，畫面才不會閃回原本的樣子
    this.#snapshot = { ...this.#data, settings: changed(settings, change) }
    this.#send(this.#request('settings.update', change))
  }

  /** 調整的途中先照這樣顯示，不送出；停下後用 `updateSettings` 存，null 是取消。 */
  previewSettings(change: SettingsChange | null) {
    this.#previewing = change
  }

  /** 看過這一項說明，之後不再自動出現。 */
  see(guide: Guide) {
    if (this.hasSeen(guide)) return
    this.#remember({ seen: [...this.remembered.seen, guide] })
    this.run('page.seen', { guide })
  }

  fold(section: Section, folded: boolean) {
    if (this.isFolded(section) === folded) return
    const others = this.remembered.folded.filter((one) => one !== section)
    this.#remember({ folded: folded ? [...others, section] : others })
    this.run('page.fold', { section, folded })
  }

  #remember(change: Partial<Remembered>) {
    this.#snapshot = { ...this.#data, remembered: { ...this.remembered, ...change } }
  }

  // ---- 使用教學 ----

  startTour() {
    this.editor.leave()
    this.hideToast()
    this.touring = true
    // 第一步要教音量、靜音與獨奏，只有總輸出的教不到獨奏
    const hasSolo = (group: GroupView | null) => this.settings.soloButton && group?.channels.some(({ isMaster }) => !isMaster)
    const found = hasSolo(this.selectedGroup) ? undefined : this.groups.find(hasSolo)
    // 結束後恢復原本的輸出
    if (found) this.#group = found.id
  }

  /** 看完或略過後不再自動出現。 */
  endTour() {
    this.touring = false
    this.#group = null
    this.see('tour')
  }

  // ---- 大小 ----

  /** 想要的大小；放不下時由畫面縮小。 */
  sizeOf = (name: SizeName): number => this.settings.sizes[name] ?? SIZES[name].min

  /** 拖曳中先照這個大小顯示，不存檔；null 是結束。 */
  previewSize(name: SizeName, wanted: number | null) {
    this.previewSettings(wanted === null ? null : { sizes: { [name]: wanted } })
  }

  /** null 是還原預設。 */
  resize = (name: SizeName, value: number | null) => this.updateSettings({ sizes: { [name]: value } })

  // ---- 排法 ----

  chooseLayout = (layout: string) => this.updateSettings({ [this.#layoutSetting]: layout })

  /** 目前的排法顯示不了某支推桿時，先改用備用的，每一支都看得到；不改變使用者選的。已經是備用的時回傳 false。 */
  showFallback(): boolean {
    if (this.layout === FALLBACK_LAYOUT) return false
    this.#unusable = this.layout
    return true
  }

  /** 改目前這種排法的選項，每種排法各記一份；沒有宣告或值不對時不改。 */
  setLayoutOption = (key: string, value: OptionValue) => this.updateSettings(optionChange('layoutOptions', this.layout, key, value))
  previewLayoutOption = (key: string, value: OptionValue) => this.previewSettings(optionChange('layoutOptions', this.layout, key, value))

  setWidgetOption = (widget: Widget, key: string, value: OptionValue) => this.updateSettings(optionChange('widgetOptions', widget, key, value))
  previewWidgetOption = (widget: Widget, key: string, value: OptionValue) => this.previewSettings(optionChange('widgetOptions', widget, key, value))

  /** 排法或小工具存自己的共用內容；不能存檔時不改。 */
  saveShared(owner: string, data: Json) {
    try {
      checkShared(data)
    } catch (error) {
      console.warn(`${owner} 的內容不能存檔`, error)
      return
    }
    // 沒寫的欄位存檔後會不見，先去掉才和重新開啟後相同
    const shared = JSON.parse(JSON.stringify(data)) as Json
    if (owner === this.layout.id) {
      this.editor.arrange(owner, { shared }, this.editor.arrangement)
      void this.editor.commitArrangement()
      return
    }
    // 小工具和排法同時存在，不能動到正在拖曳的排列
    this.#snapshot = { ...this.#data, layoutShared: { ...this.#data.layoutShared, [owner]: shared } }
    this.run('group.arrange', { layout: owner, shared })
  }

  chooseStyle = (style: string) => this.updateSettings({ style })

  /** 目前這一種的選項全部還原，其他種不變。 */
  resetLayout = () => this.updateSettings({ layoutOptions: { [this.layout.id]: null } })
  resetStyle = () => this.updateSettings({ styleOptions: { [this.style.id]: null } })

  /** 改全部推桿目前這種樣式的選項；每種樣式各記一份。 */
  setStyleOption = (key: string, value: OptionValue) => this.updateSettings(optionChange('styleOptions', this.style, key, value))
  previewStyleOption = (key: string, value: OptionValue) => this.previewSettings(optionChange('styleOptions', this.style, key, value))

  /** 不能折疊的群組略過。 */
  setFolded(ids: readonly string[], folded: boolean) {
    const { groups } = this.#data
    const changed = ids.filter((id) => this.#canFold(groups[id]) && this.#isFolded(groups[id]) !== folded)
    // 先套用再送出，展開後才能立刻捲到裡面的推桿
    const next = Object.fromEntries(changed.map((id) => [id, { ...groups[id], folded }]))
    this.#snapshot = { ...this.#data, groups: { ...groups, ...next } }
    for (const id of changed) this.run('group.update', { id, folded })
  }

  /** 使用者折疊或展開一個群組；排法可以自己決定結果。 */
  toggleFolded(id: string) {
    if (!this.#canFold(this.#data.groups[id])) return
    if (!this.actOnLayout?.({ kind: 'toggle', id })) this.setFolded([id], !this.#isFolded(this.#data.groups[id]))
  }

  /** 折疊的群組看不到裡面的推桿，跳到它之前先展開。 */
  #unfoldFor = (id: string) => {
    const { faders, groups } = this.#data
    const fader = faders[id]
    if (!fader || fader.master || !this.#folds || !this.#isFolded(groups[fader.group])) return
    this.toggleFolded(fader.group)
    // 排法可能決定不展開
    this.setFolded([fader.group], false)
  }

  /** 拖曳開始與結束。拖曳中核心不會用讀回的值改這支推桿。 */
  hold = (id: string, held: boolean) => {
    // 放開時一定要送出最後的值，而且要在 fader.hold 之前
    if (!held) this.#flush(id)
    this.#send(this.#request('fader.hold', { id, held }))
  }

  setLevel = (id: string, db: number) => {
    this.#levels.set(id, db)
    const sending = this.#sendingOf(id)
    sending.next = db
    if (sending.scheduled) return
    sending.scheduled = true
    this.#options.nextFrame(() => {
      sending.scheduled = false
      this.#flush(id)
    })
  }

  #sendingOf(id: string): Sending {
    let sending = this.#sending.get(id)
    if (!sending) {
      sending = { next: null, scheduled: false, inFlight: 0 }
      this.#sending.set(id, sending)
    }
    return sending
  }

  #flush(id: string) {
    const sending = this.#sendingOf(id)
    if (sending.next === null) return
    const db = sending.next
    sending.next = null
    sending.inFlight++
    this.#send(
      this.#request('fader.set', { id, db: toDb(db) }).finally(() => {
        sending.inFlight--
        this.#settle(id)
      }),
    )
  }

  #flushAll() {
    for (const id of this.#sending.keys()) this.#flush(id)
  }

  /** 結束或重新載入前，把還沒送出的操作送完。 */
  async flush() {
    this.#flushAll()
    await this.#options.connection.flush()
  }

  /** 沒有等待中的數值時，改回顯示核心的值。 */
  #settle(id: string) {
    const sending = this.#sendingOf(id)
    if (sending.next !== null || sending.inFlight > 0) return
    this.#levels.delete(id)
    this.#sending.delete(id)
  }

  setMute = (id: string, mute: boolean) => this.#send(this.#request('fader.mute', { id, mute }))

  /** 顯示或隱藏視窗；從視窗內按就是隱藏。 */
  toggleWindow = () => this.#send(this.#request('window.toggle', {}))

  setSolo = (id: string, solo: boolean) => this.#send(this.#request('fader.solo', { id, solo }))

  /** 由這個視窗開啟選單的按鈕；看不到選單時要關閉。 */
  #menus = new Set<string>()

  /** 按下時就呼叫。`at` 是選單的項目。回傳 `menu` 時已經開啟選單。 */
  async pressPad(id: string, at?: Path): Promise<PadPressed['status']> {
    try {
      const { status } = await this.#request('pad.press', { id, ...(at && { at }) })
      if (status === 'menu') this.#menus.add(id)
      // 選單的項目要再按一次時，選單還開著
      else if (status === 'done') this.#menus.delete(id)
      return status
    } catch (error) {
      console.warn('操作沒有完成', error)
      return 'done'
    }
  }

  /** 手放開時就呼叫，不管是哪一種功能。 */
  releasePad(id: string) {
    this.#send(this.#request('pad.release', { id }))
  }

  /** 選單關掉而沒有選。 */
  closePad(id: string) {
    if (!this.#menus.delete(id) || !this.#data.pads[id]?.menu) return
    this.#send(this.#request('pad.close', { id }))
  }

  /** 視窗失去焦點、進入編輯版面或換頁時，不留下沒有人選的選單。 */
  closePads() {
    for (const id of this.#menus) this.closePad(id)
  }

  /** 要確認的內容在等使用者再按一次；內容是它的名稱。 */
  waitingAgain = $state<string | null>(null)

  /** 執行排法或小工具要求的功能，格式和按鈕的功能相同；不正確的不執行。 */
  async runFunction(fn: Fn) {
    let copy: Fn
    try {
      // 和其他操作一起送出，不能因為它不能轉成 JSON 就全部失敗
      copy = JSON.parse(JSON.stringify(fn)) as Fn
    } catch (error) {
      console.warn('功能的格式不正確', error)
      return
    }
    const status = await this.#confirmable('function.run', { function: copy })
    this.waitingAgain = status === 'confirm' ? this.padTexts.title(copy) : null
  }

  // ---- 右鍵選單 ----

  #optionsOf(id: string): Option[] {
    const own = masterOf(this.#data.faders, this.#data.groups[id] ?? { faders: [] })?.id ?? id
    return Object.values(this.#data.options).filter((option) => option.targets.includes(own))
  }

  /** 代表這個群組的項目，例如預設輸出。有擁有者的選項只顯示在擁有者身上。 */
  #itemsOf(group: Group) {
    return Object.values(this.#data.options).flatMap((option) => {
      if (option.owned) return []
      const item = option.items.find((item) => item.group === group.id && !item.hidden)
      return item ? [{ option, item }] : []
    })
  }

  /**
   * 這支推桿現在能換到哪些其他輸出，以及要選哪一項。
   * 只看插件的宣告：屬於它的選項會移動推桿，而且有一項代表那個輸出；項目只能代表同一個插件的輸出。
   */
  placesFor(id: string): ReadonlyMap<string, { option: Option; item: string }> {
    const places = new Map<string, { option: Option; item: string }>()
    const from = this.#data.faders[id]?.group
    for (const option of this.#optionsOf(id)) {
      if (!option.moves || !this.#isOperable(option.enabled)) continue
      for (const { id: item, group, hidden } of option.items) {
        if (group !== null && group !== from && !hidden && !places.has(group)) places.set(group, { option, item })
      }
    }
    return places
  }

  /** 換到別的輸出，和從選單選擇相同。要再確認一次的先提示，再放一次才執行。 */
  async moveTo(id: string, group: string) {
    const place = this.placesFor(id).get(group)
    if (!place) return
    const status = await this.#confirmable('function.run', { function: chooseItem(place.option.id, place.item) })
    this.waitingAgain = status === 'confirm' ? this.#texts.say(place.option.name) : null
  }

  /** 推桿或輸出的選單。有寫 `only` 時只有這個選項的清單；選項不見時是 null。 */
  menuFor(id: string, only?: string): MenuView | null {
    const fader = this.#data.faders[id]
    const group = groupOf(this.#data, id)
    if (!fader && !group) return null
    const isGroup = group !== undefined
    const title = isGroup ? this.#groupName(group) : this.#channelView(fader).title
    const options = this.#optionsOf(id)
    if (only !== undefined) {
      const option = options.find((option) => option.id === only)
      return option ? { title, sections: [this.#choicesOf(option)], single: true } : null
    }
    const item = (
      kind: MenuItem['kind'],
      itemId: string,
      label: string,
      checked: boolean,
      enabled: boolean,
    ): MenuItem => ({
      id: itemId,
      label,
      note: '',
      kind,
      checked,
      enabled,
    })
    const sections: MenuView['sections'] = []

    if (!isGroup) {
      const items: MenuItem[] = []
      const operable = this.#isOperable(fader.enabled)
      if (fader.mute !== null) items.push(item('check', MENU.mute, t('mute'), fader.mute, operable))
      if (this.settings.soloButton) items.push(item('check', MENU.solo, t('solo'), fader.solo, operable))
      if (items.length > 0) sections.push({ heading: null, items })
    }
    if (options.length > 0) sections.push({ heading: null, items: options.map((option) => this.#optionRow(option)) })
    if (isGroup) {
      const items = this.#itemsOf(group).map(({ option, item: { id: itemId } }) => {
        const current = option.value === itemId
        const label = t(current ? 'currentDevice' : 'makeCurrentDevice', { name: this.#texts.say(option.name) })
        const choice = item('check', `${MENU.option}\n${option.id}\n${itemId}`, label, current, this.#isOperable(option.enabled))
        return { ...choice, symbol: this.optionImage(option) }
      })
      if (items.length > 0) sections.push({ heading: null, items })
    }
    if (isGroup && this.#folds) {
      const others = this.#visibleGroups.filter((other) => other.id !== group.id && this.#canFold(other))
      const items: MenuItem[] = []
      if (this.#canFold(group)) items.push(item('action', MENU.fold, t(this.#isFolded(group) ? 'unfoldGroup' : 'foldGroup'), false, true))
      if (others.length > 0) {
        const kind = others.every((other) => this.#isFolded(other)) ? 'unfoldAll' : 'foldOthers'
        items.push(item('action', MENU[kind], t(kind), false, true))
      }
      if (items.length > 0) sections.push({ heading: null, items })
    }
    if (isGroup) {
      const actions = group.hidden ? [] : shownActions(this.layout, 'group', this.editor.active).filter(({ key }) => this.canActOnLayout?.(key, group.id) ?? true)
      if (actions.length > 0) {
        const own = actions.map(({ key, label }) => item('action', `${MENU.act}\n${key}`, textOf(label, locale.current), false, true))
        sections.push({ heading: null, items: own })
      }
      const concealed = 'arrange' in this.layout ? this.#concealedItems(group.id) : []
      if (concealed.length > 0) sections.push({ heading: { text: t('concealedFaders'), source: '' }, items: concealed })
    }
    const { hidden } = isGroup ? group : fader
    const hideLabel = t(hidden ? 'showAgain' : isGroup ? 'hideGroup' : 'hideFader')
    const hideNote = hidden ? '' : t('hideHint')
    sections.push({ heading: null, items: [{ ...item('check', MENU.hide, hideLabel, false, true), detail: hideNote }] })
    return { title, sections }
  }

  /** 選項在選單裡只佔一列，選了才換成它的清單。 */
  #optionRow(option: Option): MenuItem {
    const { say } = this.#texts
    const page = this.#choicesOf(option)
    const chosen = option.items.find(({ id }) => id === option.value)
    return {
      id: `${MENU.choices}\n${option.id}`,
      label: say(option.name),
      value: chosen ? say(chosen.name) : '—',
      detail: this.#optionNote(option),
      note: '',
      symbol: this.optionImage(option),
      kind: 'action',
      checked: false,
      enabled: page.items.some(({ enabled }) => enabled),
      page,
    }
  }

  /** 正在切換，或現在不能切換的原因。 */
  #optionNote({ plugin, pending, enabled }: Option): string {
    if (pending) return t('optionPending')
    if (this.#isOperable(enabled)) return ''
    const { state, label } = this.#lampView(this.#data.plugins[plugin])
    return state === 'ok' || state === 'warning' ? t('optionUnavailable') : label
  }

  #choicesOf(option: Option): MenuPage {
    const { say } = this.#texts
    const enabled = this.#isOperable(option.enabled)
    const choices = option.items.filter(({ hidden }) => !hidden).map((item): MenuItem => ({
      id: `${MENU.option}\n${option.id}\n${item.id}`,
      label: say(item.name),
      note: '',
      kind: 'radio',
      checked: item.id === option.value,
      enabled,
      ...(option.displaySet && { waiting: option.pending }),
      ...(item.state !== 'usable' && { mark: this.#markView(item) }),
    }))
    return {
      heading: { text: say(option.name), source: say(this.#data.plugins[option.plugin].name) },
      items: [...choices, ...this.#checklist(option)],
    }
  }

  #markView({ state, mark }: OptionItem): MenuItem['mark'] {
    const { say } = this.#texts
    const { label, note, command } = mark ?? { label: null, note: null, command: null }
    return {
      label: label === null ? t(state === 'unusable' ? 'itemUnusable' : 'itemNeedsAction') : say(label),
      body: note === null ? '' : say(note),
      action: command && { id: `${MENU.command}\n${command.id}`, label: say(command.name) },
    }
  }

  /** 使用者可以選擇列出哪些項目時，選單最後的「選擇要顯示的…」。 */
  #checklist({ id, items, displaySet }: Option): MenuItem[] {
    if (!displaySet) return []
    const { say } = this.#texts
    const base = { note: '', enabled: true }
    return [{
      ...base,
      id: `${MENU.checklist}\n${id}`,
      label: say(displaySet.label),
      kind: 'action',
      checked: false,
      page: {
        heading: null,
        hint: t('checklistHint'),
        items: items.filter(({ off }) => !off).map(({ id: itemId, name, note, listed }) => ({
          ...base,
          id: `${MENU.listed}\n${id}\n${itemId}`,
          label: say(name),
          detail: note === null ? '' : say(note),
          kind: 'box',
          checked: listed,
        })),
      },
    }]
  }

  /** 被排法藏起來的推桿；選了就跳到看得到它的畫面。因為折疊而看不到的，展開就有，不用列。 */
  #concealedItems(group: string): MenuItem[] {
    const picked = this.picked[group]
    const view = this.groups.find(({ id }) => id === group)
    if (!picked || !view) return []
    return splitFaders(view, picked)
      .concealed.filter(({ hidden }) => !hidden)
      .map(({ id, title, soloed }) => ({
        id: `${MENU.find}\n${id}`,
        label: title,
        note: soloed ? t('solo') : '',
        kind: 'action',
        checked: false,
        enabled: true,
        jump: { type: 'fader', id },
      }))
  }

  /** 執行選單項目。回傳 `confirm` 時，要在 3 秒內再選一次才會執行。 */
  async chooseMenuItem(id: string, itemId: string): Promise<Pressed['status']> {
    const fader = this.#data.faders[id]
    const [kind, option, item] = itemId.split('\n')
    const group = groupOf(this.#data, id)
    const owner = group?.id ?? id
    if (kind === MENU.option) return this.#confirmable('function.run', { function: chooseItem(option, item) })
    if (kind === MENU.command) return this.#confirmable('function.run', { function: { type: 'command', command: option } })
    if (kind === MENU.listed) {
      const entry = this.#data.options[option]?.items.find((other) => other.id === item)
      if (entry) this.run('option.item.update', { id: option, item, hidden: entry.listed })
    }
    else if (kind === MENU.mute) this.setMute(id, !fader.mute)
    else if (kind === MENU.solo) this.setSolo(id, !fader.solo)
    else if (kind === MENU.act) this.actOnLayout?.({ kind: 'action', key: option, id: owner })
    else if (kind === MENU.fold) this.toggleFolded(owner)
    else if (kind === MENU.foldOthers || kind === MENU.unfoldAll) {
      const shown = this.#visibleGroups.map((group) => group.id)
      this.setFolded(kind === MENU.unfoldAll ? shown : [owner], false)
      if (kind === MENU.foldOthers) this.setFolded(shown.filter((other) => other !== owner), true)
    }
    else if (kind === MENU.hide) {
      const { hidden } = group ?? fader
      void this.editor.setHidden(owner, !hidden)
    }
    return 'done'
  }

  // ---- 給設定頁等獨立的畫面 ----

  get snapshot(): Snapshot {
    return this.#data
  }

  say = (say: Say): string => this.#texts.say(say)

  iconOf = (icon: ApiIcon | null): Icon => this.#icons.view(icon)

  nameOfGroup = (group: Group): string => this.#groupName(group)

  nameOfFader = (fader: Fader): string => this.#channelName(fader)

  /** 送出操作並等待結果；失敗時丟出 ApiError，由呼叫的畫面說明。 */
  request: Connection['request'] = (method, params) => this.#request(method, params)

  /** 送出操作，不等待結果。 */
  run<M extends Method>(method: M, params: Params<M>) {
    this.#send(this.#request(method, params))
  }

  // ---- 訊息 ----

  messages: MessageView[] = $derived.by(() =>
    Object.values(this.#snapshot?.messages ?? {})
      .sort((a, b) => b.time - a.time)
      .map((message) => this.#messageView(message)),
  )

  unread: { count: number; warning: boolean } = $derived.by(() => {
    const unread = Object.values(this.#snapshot?.messages ?? {}).filter((message) => !message.read)
    return { count: unread.length, warning: unread.some((message) => message.level === 'warning') }
  })

  toast: MessageView | null = $derived(this.messages.find((message) => message.id === this.#toast) ?? null)

  #messageView(message: Message): MessageView {
    const { say } = this.#texts
    const separator = locale.current === 'en' ? ', ' : '、'
    // 決定後只留結果；項目裡的推桿或按鈕可能已經不在
    const isDone = message.kind === 'change.applied' && (message.outcome === 'kept' || message.outcome === 'undone')
    if (isDone) message = { ...message, body: { key: `outcome.${message.outcome}` }, items: [] }
    const { state, percent } = this.#data.update
    const isUpdating = message.kind.startsWith('update.') && message.buttons.length > 0
    const progress = !isUpdating ? null : state === 'installing' ? 100 : percent
    return {
      id: message.id,
      level: message.level,
      title: say(message.title),
      body: message.body === null ? '' : say(message.body),
      items: message.items.map(({ title, body, target }) => ({
        title: say(title),
        body: body.map(say).join(separator),
        target: target && this.canReveal(target) ? target : null,
      })),
      buttons: progress === null ? message.buttons.map(({ id, label, primary }) => ({ id, label: say(label), primary })) : [],
      progress,
      time: message.time,
    }
  }

  /** 目標還在，可以切換過去。 */
  canReveal({ type, id }: Jump): boolean {
    const { faders, groups, pads } = this.#data
    return (type === 'fader' && id in faders) || (type === 'group' && id in groups) || (type === 'pad' && id in pads)
  }

  /** 切換到看得見目標的畫面。 */
  reveal({ type, id }: Jump) {
    if (type === 'pad') {
      this.fold('pads', false)
      return
    }
    const group = this.#data.groups[type === 'fader' ? this.#data.faders[id].group : id]
    // 隱藏的項目只有編輯版面時看得到
    if (group.hidden || this.#data.faders[id]?.hidden) this.editor.enter()
    this.selectGroup(group.id)
    this.#unfoldFor(id)
  }

  /** 版面在目前看不到的地方改變時，切換到看得到的畫面。 */
  #revealChange = (before: Snapshot) => {
    const now = this.#data
    const differs = (pick: (from: Snapshot) => unknown) => JSON.stringify(pick(before)) !== JSON.stringify(pick(now))
    const looks = ({ name, color, icon, title, style, hidden, slot, source }: Fader) =>
      [name, color, icon, title, style, hidden, slot, source]
    const isChanged = (id: string) =>
      differs(({ groups, faders }) => {
        const group = groups[id]
        return group && [group.name, group.hidden, group.faders.map((fader) => faders[fader] && looks(faders[fader]))]
      })
    const isPadChanged = differs(({ pads }) =>
      Object.values(pads).map((pad) =>
        [pad.id, pad.x, pad.y, pad.w, pad.h, pad.text, pad.style, pad.function, pad.shortcut]),
    )
    if (isPadChanged) this.fold('pads', false)

    // 換排法本身也是一步，所以復原到這裡時，選的就是當時的排法
    const isLayoutChanged = differs(({ groups, layoutShared, settings }) => [
      Object.values(groups).map(({ folded, layoutData }) => [folded, layoutData]),
      layoutShared,
      settings.layout,
      settings.layoutOptions,
    ])
    if (isLayoutChanged) this.#unusable = null
    const changed = now.groupOrder.filter(isChanged)
    if (changed.length > 0 && !changed.includes(this.selectedGroup?.id ?? '')) this.selectGroup(changed[0])
  }

  /** 跳出還沒看過的新訊息，有好幾則時是最新的一則。`before` 是上一份狀態，剛開啟時沒有。 */
  #announce(before: Snapshot | null) {
    const news = Object.values(this.#data.messages).filter((message) => isNews(message, before?.messages[message.id]))
    // 開啟時就有的不是剛發生的，按鈕不閃爍
    for (const { kind, target } of before ? news : []) {
      if (kind === 'pad.failed' && target) this.#failures.set(target.id, (this.#failures.get(target.id) ?? 0) + 1)
    }
    const unread = news.filter((message) => !message.read)
    if (this.#reading) {
      if (unread.length > 0) this.#send(this.#request('message.read', { ids: unread.map(({ id }) => id) }))
      return
    }
    const { popup } = this.settings
    // 教學期間照常累積，但不跳出來
    if (this.touring || popup === 'none') return
    const [latest] = unread
      .filter(({ attention }) => attention || (before && popup === 'all'))
      .sort((a, b) => b.time - a.time)
    if (latest) this.#toast = latest.id
  }

  openMessages() {
    this.#reading = true
    this.#toast = null
    this.#send(this.#request('message.read', {}))
  }

  closeMessages() {
    this.#reading = false
  }

  /** 收起跳出的訊息，仍留在訊息視窗。 */
  hideToast() {
    this.#toast = null
  }

  /** 從訊息視窗刪除。 */
  dismissMessage(id: string) {
    this.#send(this.#request('message.dismiss', { id }))
  }

  clearMessages() {
    this.#send(this.#request('message.clear', {}))
  }

  /** 執行訊息的按鈕。回傳 `confirm` 時，要在 3 秒內再按一次才會執行。 */
  pressMessageButton = async (id: string, button: string): Promise<Pressed['status']> => {
    const status = await this.#confirmable('message.act', { id, button })
    // 已經決定的 AI 改動留在訊息視窗，不再占著畫面
    if (this.#toast === id && this.#data.messages[id]?.outcome) this.hideToast()
    return status
  }

  // ---- 外部連線 ----

  get aiAccess() {
    return this.#data.access.ai
  }

  setAiAccess(level: Params<'access.set'>['level']) {
    this.#send(this.#request('access.set', { client: 'ai', level }))
  }

  /** 貼到 AI 工具的連線設定。 */
  async aiSetup(): Promise<string> {
    const setup = await this.#request('access.setup', {})
    return JSON.stringify({ mcpServers: { soundfader: setup } }, null, 2)
  }

  /** 送出可能要再按一次確認的操作。失敗時核心會用訊息說明。 */
  async #confirmable<M extends 'function.run' | 'message.act'>(
    method: M,
    params: Params<M>,
  ): Promise<Pressed['status']> {
    try {
      return (await this.#request(method, params)).status
    } catch (error) {
      console.warn('操作沒有完成', error)
      return 'done'
    }
  }
}

/** 把插件的選項換成其中一項。 */
const chooseItem = (option: string, item: string): Fn => ({ type: 'set', until: 'stay', items: [{ option, item }] })

/** 套用一部分修改之後的設定。 */
const changed = (settings: Settings, change: SettingsChange): Settings => ({
  ...settings,
  ...change,
  sizes: { ...settings.sizes, ...change.sizes },
  background: changeBackground(settings.background, change.background),
  layoutOptions: mergeOptions(settings.layoutOptions, change.layoutOptions),
  styleOptions: mergeOptions(settings.styleOptions, change.styleOptions),
  widgets: { ...settings.widgets, ...change.widgets } as Settings['widgets'],
  widgetOptions: mergeOptions(settings.widgetOptions, change.widgetOptions),
})

/** 只改一個選項；沒有宣告或值不對時什麼都不改。 */
function optionChange(
  saved: 'layoutOptions' | 'styleOptions' | 'widgetOptions',
  { id, options }: Pick<Widget, 'id' | 'options'>,
  key: string,
  value: OptionValue,
): SettingsChange | null {
  const option = options?.find((one) => one.id === key)
  if (!option || !accepts(option, value)) {
    console.warn(`${id} 的選項 ${key} 不能設成`, value)
    return null
  }
  const fitted = option.type === 'number' && typeof value === 'number' ? nearest(option, value) : value
  return { [saved]: { [id]: { [key]: fitted } } }
}

/** 排法、樣式與小工具的選項，格式相同。 */
type SavedOptions = Record<string, Record<string, OptionValue>>

function mergeOptions(options: SavedOptions, change: Record<string, SavedOptions[string] | null> = {}): SavedOptions {
  const changed = Object.entries(change).map(([id, values]) => [id, values ? { ...options[id], ...values } : {}])
  return { ...options, ...Object.fromEntries(changed) }
}

/** 新的訊息、同一件事又發生一次，或等待同意的期間內容有變的提案。 */
function isNews(message: Message, before: Message | undefined): boolean {
  if (!before) return true
  if (message.attention && message.time > before.time) return true
  return message.kind === 'change.proposal' && JSON.stringify(message.items) !== JSON.stringify(before.items)
}

function mergeCollection<K extends keyof Collections>(
  next: Snapshot,
  current: Snapshot,
  name: K,
  changes: Record<string, Collections[K][string] | null> | undefined,
) {
  const merged: Record<string, unknown> = { ...current[name], ...changes }
  for (const id in changes) if (changes[id] === null) delete merged[id]
  next[name] = merged as Snapshot[K]
}
