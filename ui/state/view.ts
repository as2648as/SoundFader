/** 元件要顯示的內容：由連線層整理好，元件不必認識控制接口的格式。 */
import type { AiMark } from './ai-marks.ts'
import type { Json, OptionValue } from '../layout-plugins/api.ts'
import type { ChipPart } from '../layout-plugins/view.ts'
import type { ReadyStyle } from '../style-plugins/api.ts'
import type { Widget } from '../widget-plugins/api.ts'
import type { Jump, Pad, Path, Settings } from './api.ts'

export type Icon = { kind: 'builtin'; name: string } | { kind: 'image'; url: string }

export type TitleStyle = 'text' | 'icon' | 'both'

export interface ChannelView {
  id: string
  isMaster: boolean
  title: string
  icon: Icon
  /** 顯示的是通用回退圖示，不能取代名稱。 */
  iconIsDefault: boolean
  titleStyle: TitleStyle
  color: string
  /** 目前使用的樣式與它的選項。 */
  style: ReadyStyle
  styleOptions: Record<string, OptionValue>
  /** 最底是 -Infinity；null 是還沒讀到，或沒有音量。 */
  db: number | null
  /** 軟體自己怎麼顯示這個音量，例如百分比；沒有時是空的。 */
  levelNote: string
  maxDb: number
  /** 音量表各聲道分開時要畫的聲道，從 0 開始。 */
  lanes: number[]
  /** null 是沒有靜音功能。 */
  muted: boolean | null
  soloed: boolean
  /** 實際沒有聲音：自己靜音、總靜音，或被獨奏排除。 */
  silent: boolean
  /** 軟體連線中；沒有時變淡。 */
  enabled: boolean
  /** 現在可以改變聲音：`enabled`，而且不是在編輯版面。只決定操作有沒有作用，不影響外觀。 */
  operable: boolean
  idle: boolean
  /** 選項正在套用，例如移到別的裝置。 */
  pending: boolean
  missing: 'removed' | 'unlinked' | null
  /** 只有編輯版面時會列出隱藏的項目。 */
  hidden: boolean
  /** 固定在這一格，其他推桿也不能移動它。 */
  locked: boolean
  aiMark: AiMark | null
}

export interface GroupView {
  id: string
  name: string
  /** 空間小的地方顯示的名稱：省略結尾括號，會和同一個插件的其他群組同名時不省略。 */
  shortName: string
  icon: Icon
  titleStyle: TitleStyle
  /** 提供這個群組的插件。 */
  source: { id: string; name: string }
  online: boolean
  /** 裝置停止或已移除。 */
  absent: boolean
  hidden: boolean
  /** 總覽只顯示名稱與總推桿；沒有其他推桿的群組一直是這樣。 */
  folded: boolean
  /** 除了總輸出還有其他推桿，才能折疊與展開。 */
  foldable: boolean
  /** 目前的排法替它存的內容；拖曳時是還沒存檔的。 */
  layoutData: Json
  channels: ChannelView[]
  hasMaster: boolean
  /** 目前選到這個群組的選項，例如預設輸出。 */
  badges: { id: string; label: string; note: string; symbol: string | null; accent: boolean }[]
  /** 插件要求直接顯示在標題的選項。 */
  titleOptions: { id: string; label: string; note: string; symbol: string | null; off: boolean }[]
  /** 群組本身或裡面的推桿被 AI 改過。 */
  aiMark: AiMark | null
}

export interface PadView {
  id: string
  x: number
  y: number
  w: number
  h: number
  text: string
  fontSize: number
  bold: boolean
  italic: boolean
  align: 'left' | 'center' | 'right'
  color: string | null
  background: string | null
  lamp: Pad['lamp']
  /** 亮著的部分含有靜音，燈號用紅色。 */
  mutes: boolean
  /** 等再按一次確認的是哪裡；空的是整顆按鈕，否則是選單裡的那一項。 */
  armed: Path | null
  enabled: boolean
  /** 按下會執行，見 `ChannelView.operable`。 */
  operable: boolean
  /** 失敗次數；增加時閃動。 */
  failures: number
  /** 開著的選單，或最外層的多選一有哪些選項，以及目前是第幾個。 */
  options: string[]
  current: number | null
  /** 正在等人選的多選一。 */
  menu: Path | null
  opensMenu: boolean
  /** 文字下方的第二行：插件回報的，或最外層的多選一目前是哪一個。 */
  second: { text: string; dim: boolean } | null
  /** 正在等待；`ends` 和 `performance.now()` 是同一個時鐘。 */
  wait: { ends: number; seconds: number } | null
  /** 功能有不能執行的地方，編輯版面時標示。 */
  broken: boolean
  aiMark: AiMark | null
}

export interface LampView {
  id: string
  name: string
  state: 'ok' | 'offline' | 'waiting' | 'bad' | 'warning'
  label: string
  /** 警告的說明，由插件提供。 */
  detail: string
}

/** 狀態列的小工具：插件自己畫的，或插件回報的摘要。 */
export type WidgetView = {
  /** 「插件識別碼/代號」。 */
  id: string
  name: string
  /** 提供它的插件。 */
  source: string
  /** 出錯的也不顯示，再打開一次就重試。 */
  shown: boolean
} & ({ module: Widget } | { chip: ChipPart })

export interface MenuItem {
  id: string
  label: string
  note: string
  /** 名稱前面的小圖示，圖片的網址。 */
  symbol?: string | null
  /** `box` 是勾選清單的項目，沒有勾選時也畫出方框；`back` 回到上一頁。 */
  kind: 'radio' | 'check' | 'box' | 'action' | 'back'
  checked: boolean
  enabled: boolean
  /** 等再按一次確認。 */
  armed?: boolean
  /** 選了只跳到這裡，不執行其他操作。 */
  jump?: Jump
  /** 目前選了什麼，顯示在右邊；放不下時省略，完整的在提示。 */
  value?: string
  /** 選了在同一個選單換成這一頁。 */
  page?: MenuPage
  /** 名稱下方的補充。 */
  detail?: string
  /** 選擇後可能沒有成功的選項：還在等結果。 */
  waiting?: boolean
  /** 狀態標示；選了沒有成功時，在下方顯示說明與按鈕。 */
  mark?: { label: string; body: string; action: { id: string; label: string } | null }
}

interface MenuSection {
  heading: { text: string; source: string } | null
  items: MenuItem[]
}

/** 選項的清單，最上方可以返回；有 `hint` 的是勾選清單，最下方是「完成」。 */
export interface MenuPage extends MenuSection {
  hint?: string
}

export interface MenuView {
  title: string
  sections: MenuSection[]
  /** 只有一個選項的清單，沒有「編輯…」。 */
  single?: true
}

export interface MessageView {
  id: string
  level: 'info' | 'warning'
  title: string
  body: string
  /** `target` 是目前找得到的跳轉位置。 */
  items: { title: string; body: string; target: Jump | null }[]
  buttons: { id: string; label: string; primary: boolean }[]
  /** 按下的事做到百分之幾，這時沒有按鈕；沒有在進行時是 null。 */
  progress: number | null
  /** UTC 毫秒。 */
  time: number
}

export interface StyleEvents {
  /** 不能使用，要換成別的。 */
  failed: (style: ReadyStyle, reason: unknown) => void
}

/** 編輯側欄的樣式欄位。 */
export interface StyleField {
  /** 可以選的樣式。 */
  styles: readonly ReadyStyle[]
  /** 目前用的那一種。 */
  used: string
  /** 單獨指定的目前不能用時，它的名稱與代替它的。 */
  unusable: { name: string; used: string } | null
  /** 取消單獨指定後會變成哪一種。 */
  shared: string
}

/** 每支推桿都相同、不屬於樣式的設定。 */
export type FaderLook = Pick<Settings, 'soloButton' | 'step' | 'fineStep'>

/** 輸出的顯示方式：上方分頁、清單、只留圖示的清單、展開的清單，以及選擇列上目前的輸出。 */
export type OutputShape = 'tab' | 'row' | 'rail' | 'option' | 'current'

/** 把推桿拖到別的輸出；內建畫面與自己畫的排法共用，見 fader-move.svelte.ts。 */
export interface Moving {
  /** 正在拖曳的推桿。 */
  readonly id: string | null
  /** 插件讓這支推桿換到別的輸出，而且現在可以換。 */
  canMove: (id: string) => boolean
  /** 從這個元素開始拖曳；回傳移除的函式。 */
  source: (element: HTMLElement, fader: () => string) => () => void
  /** 可以放下的輸出；`open` 在指著時展開裡面的輸出。回傳移除的函式。 */
  target: (element: HTMLElement, group: () => string, open?: () => void) => () => void
}

/** 切換輸出的分頁、清單與選擇列回報的操作。 */
export interface OutputEvents {
  move: Moving
  select: (id: string) => void
  menu: (id: string, x: number, y: number) => void
  /** 編輯版面時才有。 */
  edit?: {
    /** 正在拖曳排序的輸出。 */
    dragging: string | null
    grab: (id: string, event: PointerEvent) => void
    /** 往前或往後移一格。 */
    nudge: (id: string, step: -1 | 1, item: HTMLElement) => void
  }
}

/** 推桿回報的操作；元件不直接呼叫核心。 */
export interface ChannelEvents {
  hold: (id: string, held: boolean) => void
  level: (id: string, db: number) => void
  mute: (id: string, mute: boolean) => void
  solo: (id: string, solo: boolean) => void
  menu: (id: string, x: number, y: number) => void
  styles: StyleEvents
  /** 預覽沒有。 */
  move?: Moving
  /** 編輯版面時才有。 */
  edit?: ChannelEditing
}

export interface ChannelEditing {
  /** 側欄正在編輯的推桿。 */
  selected: string | null
  /** 正在拖曳排序的推桿。 */
  dragging: string | null
  select: (id: string) => void
  show: (id: string) => void
  grab: (id: string, event: PointerEvent) => void
  /** 往前或往後移一格。 */
  nudge: (id: string, step: -1 | 1) => void
}
