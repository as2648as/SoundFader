/** 控制接口的格式，和 crates/sf-api 相同。介面其他地方只從這裡取得這些型別。 */
import type { Json, Measure, Option as LayoutOption, OptionValue, Text } from '../layout-plugins/api.ts'
import type { Layer } from '../layout/layers.ts'
import type { SizeName } from '../layout/sizes.ts'
import type { ScreenName } from './screens.ts'

/** 音量，單位 dB；JSON 沒有負無限大，所以寫成文字。 */
export type Db = number | '-inf'

/** 要顯示的文字：原文，或代號與參數。有 `plugin` 時用該插件的語言檔。 */
export type Say = string | { key: string; args?: Record<string, number | Say>; plugin?: string } | Text

/** `absent` 是裝置或來源不在；`unlinked` 是裝置都在，但軟體裡沒有這條路由。 */
export type Availability = 'active' | 'idle' | 'absent' | 'unlinked'
export type Direction = 'vertical' | 'horizontal'
export type ApiIcon = { builtin: string } | { plugin: string; id: string }

/** 在畫面裡執行的能力：主畫面的排法、推桿的樣式、狀態列的小工具。 */
export const MODULES = ['layouts', 'styles', 'widgets'] as const
export type ModuleAbility = (typeof MODULES)[number]
/** 插件的能力；`device` 是控制軟體或裝置。 */
export type Ability = 'device' | ModuleAbility

/** 插件提供的一種排法、樣式或小工具。 */
export interface ModuleItem {
  /** 「插件識別碼/代號」。 */
  id: string
  name: Text
  options?: LayoutOption[]
}

/** 插件在畫面裡執行的檔案。 */
export interface Module {
  /** `loading` 是等畫面載入並回報。 */
  state: 'disabled' | 'loading' | 'ready' | 'failed'
  /** 目前開放載入的編號，內容改變時一定不同；不能載入時是 null。 */
  load: number | null
  /** 失敗的原因：讀不到檔案、內容不能使用、使用時畫面沒有回應，或使用者選擇先不使用。 */
  problem: 'unreadable' | 'invalid' | 'stuck' | 'skipped' | null
  items: ModuleItem[]
}

export interface Plugin {
  id: string
  name: Say
  version: string
  builtin: boolean
  /** 內建插件在清單的順序；外部插件依名稱排列。 */
  order: number
  enabled: boolean
  /** 讀不出來時是空的。 */
  provides: Ability[]
  /** `active` 是使用中，而且沒有要連線的軟體，例如只有排法的插件。 */
  state:
    | 'disabled'
    | 'active'
    | 'starting'
    | 'connected'
    | 'offline'
    | 'restarting'
    | 'failed'
    | 'incompatible'
  reason: Say | null
  warning: boolean
  /** 這次連線已經收過清單；之前還不知道有哪些輸出與來源。 */
  listed: boolean
  /** 正在尋找軟體裡已經接通的路由。 */
  searching: boolean
  /** 提供的排法、樣式與小工具；沒有這種能力時是 null。 */
  layouts: Module | null
  styles: Module | null
  widgets: Module | null
  /** 正在控制的軟體名稱與版本。以下在插件沒有執行時都是空的 */
  software: Say | null
  /** 狀態列的小工具，代號固定是 `summary`；`hidden` 是預設不顯示。 */
  summary: { name: Say; value: Say; icon: string | null; note: Say | null; action: Fn | null; hidden: boolean } | null
  info: InfoSection[]
  settings: FieldGroup[]
  /** 可以開啟插件自己的視窗。 */
  window: boolean
  /** 啟動時不接受存檔的設定，目前使用預設值；內容是原因。 */
  refused: Say | null
}

/** 有要連線的軟體，才有連線狀態。讀不出來的插件當成有，才會顯示成無法啟動。 */
export const hasDevice = ({ provides }: Pick<Plugin, 'provides'>) => provides.length === 0 || provides.includes('device')

/** 沒有標題的列在「狀態」，有標題的放在頁面最後。 */
export interface InfoSection {
  title: Say | null
  rows: { name: Say; note: Say | null; value: Say; detail: Say | null }[]
  note: Say | null
}

export type SettingValue = boolean | number | string

/** 有 `button` 時收在對話框，按「套用」才一次送出。 */
export interface FieldGroup {
  title: Say | null
  button: Say | null
  fields: Field[]
}

/** 一個設定怎麼顯示；裝置的設定頁，以及排法、樣式與小工具的選項共用。 */
export type FieldShape = { id: string; name: Say; note?: Say | null; when?: Record<string, SettingValue> } & (
  | { type: 'switch' }
  | { type: 'choice'; items: { id: string; name: Say; note?: Say | null; icon?: string | null }[] }
  | {
      type: 'number'
      min: number
      max: number
      step?: number
      unit?: Say | null
      auto?: Say | null
      measure?: Measure
    }
  | { type: 'text'; maxLength?: number }
  /** 把 1 到 `size` 切成幾段；值是使用者指定的，`auto` 是插件判斷的，寫法見 `layout/split.ts`。 */
  | { type: 'split'; size: number; auto: string | null }
)

/** 可以放在對話框與主畫面的；切分只有設定頁畫得出來。 */
export type OptionShape = Exclude<FieldShape, { type: 'split' }>

export type Field = FieldShape & { value: SettingValue }

export interface Group {
  id: string
  plugin: string
  name: string | null
  defaultName: Say
  icon: ApiIcon | null
  hidden: boolean
  /** 群組並列的排法只顯示名稱與總推桿。 */
  folded: boolean
  /** 小面板自己的一份；外層是主畫面的。 */
  flyout: Pick<Group, 'hidden' | 'folded' | 'faders'>
  /** 各種排法替這個群組存的內容，以排法的識別碼為鍵。 */
  layoutData: Record<string, Json>
  listed: boolean
  availability: Availability
  online: boolean
  faders: string[]
  /** 使用者可以把來源接到這裡。 */
  routable: boolean
}

/** 包含總推桿；總推桿的識別碼就是群組的識別碼。 */
export interface Fader {
  id: string
  group: string
  plugin: string
  master: boolean
  name: string | null
  defaultNames: Say[]
  color: string
  icon: ApiIcon | null
  title: 'text' | 'icon' | 'both' | null
  /** 單獨指定的樣式；null 是跟著全部推桿。 */
  style: string | null
  /** 有只屬於這一支的外觀，沒有時全部跟著來源。 */
  ownLook: boolean
  db: Db | null
  /** 軟體自己怎麼顯示這個音量；插件沒有提供時是 null。 */
  display: Say | null
  /** `max` 是實際的上限：`maxDb` 和 `software` 中較低的。`software` 是軟體自己的上限，沒有時是 null。 */
  range: { min: Db; max: Db; software: number | null } | null
  /** 使用者設定的最大音量；null 是預設的 +12。 */
  maxDb: number | null
  mute: boolean | null
  solo: boolean
  silent: boolean
  enabled: boolean
  availability: Availability
  hidden: boolean
  listed: boolean
  slot: number | null
  /** 總推桿沒有來源。 */
  source: string | null
  /** 屬於哪幾類，也就是 Target 的 `kind`。 */
  kinds: string[]
  /** 軟體裡沒有這條路由，所以可以刪除。 */
  removable: boolean
  channels: number
  heldBy: string | null
  guarded: boolean
  /** 小面板自己的一份；外層是主畫面的。 */
  flyout: Pick<Fader, 'hidden'>
  path: 'direct'
  effects: []
}

export interface OptionItem {
  id: string
  name: Say
  /** 顯示在群組標題。 */
  shortName: Say | null
  /** 代表關閉。 */
  off: boolean
  /** 不列在選單；使用中的一律是 false。 */
  hidden: boolean
  /** 設定成列在選單；使用中的即使是 false 也會顯示。 */
  listed: boolean
  note: Say | null
  /** `needsAction` 要先處理，例如取得授權；兩種都仍可選擇。 */
  state: 'usable' | 'needsAction' | 'unusable'
  /** 插件對狀態的說明；`command` 是可以執行的指令。 */
  mark: { label: Say | null; note: Say | null; command: { id: string; name: Say } | null } | null
  /** 這一項代表的群組；那個群組會直接顯示這一項。 */
  group: string | null
}

export interface Option {
  id: string
  plugin: string
  name: Say
  items: OptionItem[]
  value: string | null
  pending: boolean
  targets: string[]
  inTitle: boolean
  shortName: Say | null
  /** 標題與選單的小圖示；只取形狀，顏色跟著文字。 */
  icon: ApiIcon | null
  /** 標題的標籤用強調的顏色。 */
  accent: boolean
  /** `id` 相同的選項共用一份「要顯示哪些項目」；`label` 是開啟勾選清單的文字。 */
  displaySet: { id: string; label: Say } | null
  moves: boolean
  /** 屬於 `targets`，只顯示在那裡；沒有擁有者的才顯示在項目的 `group`。 */
  owned: boolean
  risky: boolean
  enabled: boolean
}

export interface Switch {
  id: string
  plugin: string
  name: Say
  on: boolean | null
  enabled: boolean
}

export interface Command {
  id: string
  plugin: string
  name: Say
  risky: boolean
  /** 能不能放到按鈕。 */
  assignable: boolean
  /** 按住時有作用，放開就停止。 */
  hold: boolean
  enabled: boolean
}

/** 指定的推桿，或同一類的所有推桿：同一個來源 (`<插件>/<來源>`) 或 MASTERS。 */
export type Target = { faders: string[] } | { kind: string }

/** 所有總輸出。 */
export const MASTERS = 'soundfader/master'

/** 推桿的內容：`db` 與 `by` 只能有一個，三項至少要有一項，沒寫的不變。 */
export interface Change {
  db?: Db
  by?: number
  mute?: boolean
}

/** 「調整」的一項內容。 */
export type Item = (Target & Change) | { option: string; item: string } | { switch: string; on: boolean }

/** `stay` 維持這樣，`press` 再按一次恢復原狀，`release` 放開就恢復原狀。 */
export type Until = 'stay' | 'press' | 'release'

/** 按鈕接上的功能。`confirm` 是要再按一次確認。 */
export type Fn = (
  /** 送出 `capture` 時，核心把 `items` 換成目前的狀態；讀不到的推桿保留送出的內容。 */
  | { type: 'set'; until: Until; items: Item[]; capture?: true }
  | { type: 'sequence'; steps: Fn[] }
  /** `next` 是每按一次換到下一個；沒有寫是開啟選單。 */
  | { type: 'choose'; next?: boolean; choices: Choice[] }
  | { type: 'wait'; seconds: number }
  | { type: 'command'; command: string }
) & { confirm?: boolean }

export interface Choice {
  name: string
  function: Fn
}

/** 從按鈕的功能往裡走：依序執行的第幾步、多選一的第幾個；空的是最外層。 */
export type Path = number[]

/** 功能裡不能執行的地方：找不到對象，或放在等待之後，但需要有人確認、按住或選擇。 */
export interface Problem {
  at: Path
  /** 調整的第幾項；整個功能都有問題時是 null。 */
  item: number | null
  reason: 'missing' | 'confirm' | 'hold' | 'menu'
}

export interface Pad {
  id: string
  x: number
  y: number
  w: number
  h: number
  text: string
  style: {
    size: number
    bold: boolean
    italic: boolean
    align: 'left' | 'center' | 'right'
    color: string | null
    background: string | null
  }
  function: Fn
  /** 亮代表再按一次或放開會關掉；`none` 是這個功能不會亮。 */
  lamp: 'none' | 'off' | 'half' | 'on'
  /** 亮著的部分含有靜音。 */
  mutes: boolean
  /** 開著的選單，或最外層的多選一，目前是第幾個。 */
  current: number | null
  /** 插件替指令回報的第二行文字。 */
  label: Say | null
  /** 正在等人選的多選一。 */
  menu: Path | null
  /** 等再按一次確認的是哪裡；空的是整顆按鈕，否則是選單裡的那一項。 */
  armed: Path | null
  /** 正在等待；`ends` 和 `Snapshot.ticks` 是同一個時鐘，單位毫秒。 */
  wait: { ends: number; seconds: number } | null
  enabled: boolean
  /** 這一次按下需要什麼。 */
  needs: { person: boolean; hold: boolean; confirm: boolean; menu: boolean }
  problems: Problem[]
  /** 用快捷鍵按下它；null 是沒有設定。 */
  shortcut: ({ keys: string } & ShortcutReach) | null
}

export interface Jump {
  type: 'fader' | 'group' | 'pad' | 'settings' | 'plugin'
  id: string
}

export interface Message {
  id: string
  time: number
  kind: string
  level: 'info' | 'warning'
  title: Say
  body: Say | null
  items: { title: Say; body: Say[]; target: Jump | null }[]
  buttons: { id: string; label: Say; primary: boolean }[]
  target: Jump | null
  read: boolean
  attention: boolean
  outcome: 'kept' | 'undone' | 'retried' | 'shown' | null
}

export interface Source {
  id: string
  plugin: string
  name: Say
  availability: Availability
  meters: number
}

export interface Settings {
  language: 'system' | 'zh-TW' | 'zh-CN' | 'ja' | 'en'
  startWithWindows: boolean
  /** 每次開啟都留在系統匣，不顯示視窗。 */
  startHidden: boolean
  closeToTray: boolean
  alwaysOnTop: boolean
  popup: 'needed' | 'all' | 'none'
  aiMark: 'flash' | 'tag' | 'none'
  updateMode: UpdateMode
  /** 也接收 GitHub 上標成 Pre-release 的版本。 */
  betaUpdates: boolean
  /** 定時把記憶體與 CPU 用量寫進紀錄檔。 */
  logUsage: boolean

  /** 主畫面的排法，寫成「插件識別碼/排法代號」；插件可能停用或移除了，不一定找得到。 */
  layout: string
  /** 使用者改過的選項：排法的識別碼 → 選項 → 值。 */
  layoutOptions: Record<string, Record<string, OptionValue>>
  /** 使用者選過要不要顯示的小工具；沒有寫的由插件決定。 */
  widgets: Record<string, boolean>
  widgetOptions: Record<string, Record<string, OptionValue>>

  /** 使用者拖曳調整過的大小，單位 px；null 是預設。 */
  sizes: Record<SizeName, number | null>
  background: Background
  accent: string
  /** 推桿的樣式，寫成「插件識別碼/樣式代號」；和排法一樣不一定找得到。 */
  style: string
  /** 使用者改過的選項：樣式的識別碼 → 選項 → 值。 */
  styleOptions: Record<string, Record<string, OptionValue>>
  /** 系統匣小面板的排法與樣式，寫法和主畫面的相同，各自記一份。 */
  flyout: string
  flyoutOptions: Record<string, Record<string, OptionValue>>
  flyoutStyle: string
  flyoutStyleOptions: Record<string, Record<string, OptionValue>>
  soloButton: boolean

  step: number
  fineStep: number
}

/** 疊在底色上的圖怎麼調整。 */
export interface Look {
  /** 以寬 1180 的視窗來看是幾個 px。 */
  blur: number
  /** 混入多少底色，百分比。 */
  dim: number
  /** 100 是原本的顏色。 */
  saturation: number
}

/** 背景透出來時，每一層疊上多少顏色：負數是那一層的深色，正數是共用的亮色，數值是不透明度的百分比。 */
export type Layers = Record<Layer, number>

/** 背景是底色，上面可以疊一張圖；每種來源各記一份調整。 */
export interface Background {
  /** 圖從哪裡來：沒有、桌布、視窗後面，或自己的圖片。 */
  source: 'solid' | 'mica' | 'acrylic' | 'image'
  layers: Layers
  mica: Look
  /** Windows 負責模糊與上色，所以只有壓暗有作用。 */
  acrylic: Look
  image: Look
  /** 自己的圖片放在哪裡，換圖片時重設。 */
  place: { fit: 'fill' | 'contain'; zoom: number; x: number; y: number }
}

export type BackgroundChange = { [K in keyof Background]?: K extends 'source' ? Background[K] : Partial<Background[K]> }

/** 看過就不再自動出現的說明：使用教學，以及關閉後會留在系統匣。 */
export type Guide = 'tour' | 'tray'

/** 可以收合的區域：主畫面的按鈕區，以及設定頁的樣式預覽。 */
export type Section = 'pads' | 'preview'

/** 程式記得的事，不是設定；只有視窗能改。 */
export interface Remembered {
  seen: string[]
  folded: string[]
  /** 小面板自己的一份；外層是主畫面的。 */
  flyout: Pick<Remembered, 'folded'>
  /** 選好的背景圖片，`name` 是原本的檔名；沒有圖片時是 null。 */
  image: { name: string } | null
}

/** 存選項的設定：識別碼 → 選項 → 值。 */
export const OPTION_FIELDS = ['layoutOptions', 'styleOptions', 'flyoutOptions', 'flyoutStyleOptions', 'widgetOptions'] as const
export type OptionField = (typeof OPTION_FIELDS)[number]

/** 更新設定時，巢狀物件也只要寫要改的欄位；一種排法、樣式或小工具的選項寫 null 時還原預設值。 */
export type SettingsChange = {
  [K in keyof Settings]?: K extends 'background'
    ? BackgroundChange
    : K extends OptionField
      ? Record<string, Record<string, OptionValue> | null>
      : K extends 'widgets' | 'sizes'
        ? Partial<Settings[K]>
        : Settings[K]
}

export const changeBackground = (now: Background, change: BackgroundChange = {}): Background => ({
  source: change.source ?? now.source,
  layers: { ...now.layers, ...change.layers },
  mica: { ...now.mica, ...change.mica },
  acrylic: { ...now.acrylic, ...change.acrylic },
  image: { ...now.image, ...change.image },
  place: { ...now.place, ...change.place },
})

/** 什麼時候更新：按了才更新、下次結束時、閒置時自動重新啟動、不自動檢查。 */
export type UpdateMode = 'ask' | 'onQuit' | 'auto' | 'off'

export interface Update {
  /** 執行中的版本。 */
  current: string | null
  /** 免安裝版不能，只能開啟下載頁。 */
  canInstall: boolean
  state: 'idle' | 'checking' | 'latest' | 'available' | 'downloading' | 'ready' | 'installing' | 'failed'
  /** 有新版時才有。 */
  version: string | null
  /** 找到的新版是測試版。 */
  beta: boolean
  notes: string | null
  /** 下載了百分之幾。 */
  percent: number | null
  /** 上次檢查為什麼沒有結果；自動檢查的 `state` 不是 `failed`，不必告訴使用者。 */
  problem: Say | null
}

/** 以識別碼為鍵的項目；變更通知只列出有變的，null 代表已移除。 */
export interface Collections {
  plugins: Record<string, Plugin>
  groups: Record<string, Group>
  faders: Record<string, Fader>
  pads: Record<string, Pad>
  options: Record<string, Option>
  switches: Record<string, Switch>
  commands: Record<string, Command>
  messages: Record<string, Message>
}

/** 可以用快捷鍵執行的功能；按鍵寫成 `Ctrl+Alt+Shift+Win+KeyM`，沒有設定時是 null。 */
export interface ShortcutFeature extends ShortcutReach {
  id: string
  name: Say
  keys: string | null
  /** 預設的按鍵。 */
  default: string | null
  /** 不能更改。 */
  fixed: boolean
}

/** 在其他程式中也有效的設定。 */
export interface ShortcutReach {
  global: boolean
  /** 用目前的按鍵時，不能在其他程式中也有效的原因。 */
  blocked: 'typing' | 'confirm' | 'menu' | 'pointer' | 'window' | null
  /** 向 Windows 登記時沒有成功的原因。 */
  problem: 'taken' | 'unavailable' | null
}

/** 在其他程式中按了快捷鍵，要由畫面執行的功能。 */
export interface ShortcutRun {
  id: string
  /** 原本不是正在使用 SoundFader，主程式已經叫出視窗。 */
  opens: boolean
}

/** 有變時整份送出的項目。 */
export interface Wholes {
  groupOrder: string[]
  /** 主要輸出，例如 Windows 的預設輸出；`option` 是用來換成別的輸出的選項，沒有插件標示時是 null。 */
  main: { group: string; option: string | null } | null
  /** 各種排法存的共用內容，以排法的識別碼為鍵。 */
  layoutShared: Record<string, Json>
  /** 小面板自己的一份；外層是主畫面的。系統匣圖示的滾輪也用這裡的主要輸出。 */
  flyout: Pick<Wholes, 'groupOrder' | 'main' | 'layoutShared'>
  sources: Source[]
  settings: Settings
  remembered: Remembered
  access: Record<string, 'off' | 'view' | 'control' | 'ask'>
  update: Update
  /** 編輯版面的修改還可以復原幾步；離開編輯後仍保留到程式關閉。 */
  undoSteps: number
  /** 可以用快捷鍵執行的功能，依設定頁的順序。 */
  features: ShortcutFeature[]
}

/** 改哪一個畫面的；沒寫是主畫面。 */
interface OnScreen {
  screen?: ScreenName
}

export interface Snapshot extends Collections, Wholes {
  rev: number
  /** 核心送出時的時間，單位毫秒；和系統時間無關，只用來換算還剩多久。 */
  ticks: number
}

export interface Changed {
  rev: number
  ticks: number
  state: { [K in keyof Collections]?: Record<string, Collections[K][string] | null> } & Partial<Wholes>
}

export interface MeterTable {
  version: number
  columns: { id: string; channel: number }[]
}

/** `confirm`：3 秒內要再送一次同樣的操作才會執行。 */
export interface Pressed {
  status: 'done' | 'confirm'
}

/** `menu`：開啟了選單，見 `Pad.menu`。 */
export interface PadPressed {
  status: Pressed['status'] | 'menu'
}

export type Configured = { status: 'done' } | { status: 'refused'; reason: Say | null }

export type ErrorCode =
  | 'invalidParams'
  | 'unknownMethod'
  | 'notFound'
  | 'offline'
  | 'unsupported'
  | 'denied'
  | 'localOnly'
  | 'held'
  | 'conflict'
  | 'failed'

type Nothing = Record<string, never>
type ById = { id: string }

/** 可以設定的按鈕欄位；其餘由核心計算。 */
export type PadSetup = Pick<Pad, 'x' | 'y' | 'w' | 'h' | 'text' | 'style' | 'function'>

/** 外觀也只要寫要改的欄位。 */
export type PadChange = Partial<Omit<PadSetup, 'style'>> & { style?: Partial<Pad['style']> }

/** 名稱、顏色、圖示、標題與樣式；null 恢復預設。 */
export interface LookChange {
  name?: string | null
  color?: string | null
  /** 內建圖示的名稱。 */
  icon?: string | null
  title?: Fader['title']
  /** 單獨指定的樣式。 */
  style?: string | null
}

export interface FaderChange extends LookChange {
  /** null 是恢復預設。 */
  maxDb?: number | null
  hidden?: boolean
  locked?: boolean
  /** 只有可以接收來源的群組能換；和目前相同時是重新接通。 */
  source?: string
}

/** 目前畫面用到的操作與結果。 */
export interface Methods {
  'state.subscribe': [params: Nothing, result: Snapshot]
  'state.get': [params: Nothing, result: Snapshot]
  'meters.unsubscribe': [params: Nothing, result: Nothing]
  'meters.subscribe': [params: { faders: string[]; sources?: string[]; format?: 'binary' | 'json' }, result: MeterTable]
  'plugin.texts': [params: { plugin: string; language: string }, result: { texts: Record<string, string> }]
  'plugin.icon': [
    params: { plugin: string; icon: string },
    result: { type: 'image/png' | 'image/svg+xml'; data: string },
  ]
  'fader.set': [params: ById & { db: Db }, result: { db: Db }]
  'fader.mute': [params: ById & { mute: boolean }, result: Nothing]
  'fader.solo': [params: ById & { solo: boolean }, result: Nothing]
  'fader.hold': [params: ById & { held: boolean }, result: Nothing]
  'fader.add': [params: { group: string; source: string; name?: string }, result: ById]
  'fader.update': [params: ById & OnScreen & FaderChange, result: Nothing]
  'fader.remove': [params: ById, result: { undo: string }]
  /** 沒有自己設定的每一支都跟著變。 */
  'source.update': [params: ById & LookChange, result: Nothing]
  /** 只要列出畫面上的推桿，沒列出的留在原位。 */
  'fader.order': [params: { group: string; ids: string[] }, result: Nothing]
  /** 只列出要調整的群組，沒列出的留在原位。 */
  'group.order': [params: { ids: string[] }, result: Nothing]
  /** 排法的一次調整：順序、折疊與排法存的內容一起換；`data` 與 `folded` 只列有改變的群組，`shared` 沒寫是不變，null 是清掉。折疊與 `shared` 只改一個畫面，其他共用。 */
  'group.arrange': [
    params: OnScreen & { layout: string; order?: string[]; data?: Record<string, Json>; shared?: Json; folded?: Record<string, boolean> },
    result: Nothing,
  ]
  /** 名稱共用；隱藏與折疊只改一個畫面。 */
  'group.update': [params: ById & OnScreen & { name?: string | null; hidden?: boolean; folded?: boolean }, result: Nothing]
  'changes.undo': [params: { undo: string }, result: Nothing]
  'pad.add': [params: Pick<PadSetup, 'x' | 'y' | 'w' | 'h'> & Partial<PadSetup>, result: ById]
  'pad.update': [params: ById & PadChange, result: Nothing]
  'pad.place': [params: { pads: (ById & Pick<Pad, 'x' | 'y' | 'w' | 'h'>)[] }, result: Nothing]
  'pad.remove': [params: ById, result: { undo: string }]
  /** 按下時就送出。`at` 是選單的項目：`Pad.menu` 再加上第幾個。 */
  'pad.press': [params: ById & { at?: Path }, result: PadPressed]
  /** `id` 是功能或按鈕。`keys` 是 null 時清除；`replace` 是按鍵已經有別的用途時換過來。 */
  'shortcut.set': [params: ById & { keys?: string | null; global?: boolean; replace?: boolean }, result: Nothing]
  /** 顯示或隱藏視窗，和系統匣選單的第一項相同。 */
  'window.toggle': [params: Nothing, result: Nothing]
  /** 正在等使用者按下新的快捷鍵，這時在其他程式中也有效的都先停用。 */
  'shortcut.record': [params: { on: boolean }, result: Nothing]
  /** 手放開時就送出，不管是哪一種功能。 */
  'pad.release': [params: ById, result: Nothing]
  /** 選單關掉而沒有選；沒有開著時沒有作用。 */
  'pad.close': [params: ById, result: Nothing]
  /** 等於按一顆沒有畫面的按鈕然後馬上放開；內容相同就是同一顆。 */
  'function.run': [params: { function: Fn }, result: Pressed]
  /** 有 `displaySet` 時，套用到共用的所有選項。 */
  'option.item.update': [params: ById & { item: string; hidden: boolean }, result: Nothing]
  'message.read': [params: { ids?: string[] }, result: Nothing]
  'message.dismiss': [params: ById, result: Nothing]
  'message.clear': [params: Nothing, result: Nothing]
  'message.act': [params: ById & { button: string }, result: Pressed]
  'settings.update': [params: SettingsChange, result: Nothing]
  /** 用檔案總管開啟。 */
  'logs.open': [params: Nothing, result: Nothing]
  /** 位置由使用者選；`saved` 是 false 時取消了。 */
  'logs.export': [params: Nothing, result: { saved: boolean }]
  'image.choose': [params: Nothing, result: { name: string | null }]
  'plugin.enable': [params: ById, result: Nothing]
  'plugin.disable': [params: ById, result: Nothing]
  'plugin.restart': [params: ById, result: Nothing]
  'plugin.add': [params: Nothing, result: { id: string | null }]
  'plugin.remove': [params: ById, result: Nothing]
  /** 只寫要改的設定。插件不接受時全部不變。 */
  'plugin.configure': [params: ById & { values: Record<string, SettingValue> }, result: Configured]
  'plugin.window': [params: ById, result: Configured]
  'access.set': [params: { client: string; level: Wholes['access'][string] }, result: Nothing]
  /** AI 工具要啟動的程式。 */
  'access.setup': [params: Nothing, result: { command: string; args: string[] }]
  /** 結果從狀態的 `update` 取得。 */
  'update.check': [params: Nothing, result: Nothing]
  /** 需要時先下載，完成後重新啟動；免安裝版是開啟下載頁。 */
  'update.install': [params: Nothing, result: Nothing]
  /** 編輯版面期間可以逐步復原；離開就清空。 */
  'edit.begin': [params: Nothing, result: Nothing]
  'edit.end': [params: Nothing, result: Nothing]
  /** 之後的修改算新的一步；在那之前的合併成同一步。 */
  'edit.step': [params: Nothing, result: Nothing]
  /** `nothing`：剩下的都已經被別處改過，沒有可以還原的內容。 */
  'edit.undo': [params: Nothing, result: { status: 'done' | 'nothing' }]
  /** 使用者正在操作視窗；`busy` 時不能自動重新啟動。 */
  'page.activity': [params: { busy: boolean }, result: Nothing]
  'page.seen': [params: { guide: Guide }, result: Nothing]
  'page.fold': [params: OnScreen & { section: Section; folded: boolean }, result: Nothing]
  /** 載入插件檔案的結果；`items` 是 null 時不能使用。 */
  'page.module': [
    params: { plugin: string; ability: ModuleAbility; load: number; items: ModuleItem[] | null },
    result: Nothing,
  ]
}

export type Method = keyof Methods
export type Params<M extends Method> = Methods[M][0]
export type Result<M extends Method> = Methods[M][1]

/** 編輯版面時，核心會記成一步、可以復原的操作。 */
export const EDITS: ReadonlySet<Method> = new Set<Method>([
  'fader.add',
  'fader.update',
  'source.update',
  'fader.remove',
  'fader.order',
  'group.order',
  'group.arrange',
  'group.update',
  'option.item.update',
  'pad.add',
  'pad.update',
  'pad.place',
  'pad.remove',
  'shortcut.set',
  'settings.update',
])

export class ApiError extends Error {
  readonly code: ErrorCode
  /** 有關的項目或原因的代號，例如已經使用這組按鍵的按鈕。 */
  readonly target: string | undefined

  constructor(code: ErrorCode, message: string, target?: string) {
    super(message)
    this.code = code
    this.target = target
  }
}

export interface ConnectionHandlers {
  changed: (change: Changed) => void
  meterTable: (table: MeterTable) => void
  shortcut: (run: ShortcutRun) => void
  /** 二進位格式：u32 版本，後面每個聲道一個 f32，都是 little-endian。 */
  meters: (frame: ArrayBuffer) => void
}

/** 連接核心的方式：Tauri 或假資料，之後還有 WebSocket。畫面不知道自己連到哪一種。 */
export interface Connection {
  /** 失敗時丟出 ApiError。 */
  request<M extends Method>(method: M, params: Params<M>): Promise<Result<M>>
  /** 等到已經呼叫的操作都送達核心；不等結果。 */
  flush(): Promise<void>
  /** 開始接收通知；回傳停止的函式。 */
  listen(handlers: ConnectionHandlers): () => void
}
