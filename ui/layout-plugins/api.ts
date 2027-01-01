/**
 * 只算位置的排法的接口，第 1 版。說明與範例見 docs/layout-plugins.md 與 docs/layout-plugins-free.md。
 * 自己畫整個主畫面的排法見 view.ts。
 *
 * 插件只從這裡匯入型別。傳入與傳回的內容都能轉成 JSON，所以插件也能放在 Web Worker 執行。
 */

import type { ReadyView } from './view.ts'

/** 一種排法：只算位置，或自己畫整個主畫面。 */
export type Layout = LayoutPlugin | ReadyView

export type Json = null | boolean | number | string | Json[] | { [key: string]: Json }

/** 顯示的文字；沒有寫的語言改用英文。 */
export interface Text {
  en: string
  'zh-TW'?: string
  'zh-CN'?: string
  ja?: string
}

export interface LayoutPlugin {
  api: 1
  /** 小寫英數與連字號，存檔用，發布後不可更改。 */
  id: string
  name: Text
  /** 34 x 22 的 SVG path，用填滿的方式畫。 */
  icon: string
  /** 主程式依宣告畫出選項。 */
  options?: Option[]
  /** 編輯版面時支援的動作；除了 `move: 'order'` 以外都要寫 `change`。 */
  edit?: Edit
  /** 排法自己的動作；觸發時 `change` 收到 `action`。 */
  actions?: ActionItem[]
  /** `own`：自訂按鈕區放在 `arrange` 傳回的 `pads`；沒寫時主程式放在下方。 */
  pads?: 'own'
  /** 依選項決定群組裡的推桿怎麼畫；在 `arrange` 之前執行，主程式依結果算出 `forms`。 */
  look?(options: Record<string, OptionValue>): Look
  /**
   * 挑選各群組要顯示的推桿與順序；只列要改變的群組，沒列的用預設：展開時全部，折疊時只有總輸出。
   * 在 `arrange` 之前執行，主程式依結果算出 `forms`。
   */
  select?(input: SelectInput): Record<string, string[]>
  arrange(input: Input): Result
  change?(input: Input, action: Action): Change
}

export interface Look {
  /** 隱藏的群組在編輯版面時，以及排不出來而改用備用的排法時，用哪一種呈現方式；預設是 `rows`。 */
  form?: 'strips' | 'rows'
  /** 直向的推桿在群組裡靠哪一邊，預設置中。 */
  align?: 'left' | 'center' | 'right'
  /** `form` 那一種推桿固定多高 (px)：直向是操作區，橫向是整列。null 是依空間調整。 */
  faderHeight?: number | null
  /** 直向的推桿固定多寬 (px)，總輸出會再寬一點。null 是依空間調整；`form` 是 `rows` 時沒有作用。 */
  faderWidth?: number | null
}

export interface Edit {
  /** `order`：主程式調整順序；`free`：放在哪裡由 `change` 決定。 */
  move?: 'order' | 'free'
  resize?: boolean
  /** 各群組可以單獨選直向或橫向。 */
  direction?: boolean
  /** 折疊與展開由 `change` 決定，不在編輯版面時也一樣；沒寫時主程式直接切換那個群組。 */
  toggle?: boolean
}

export interface ActionItem {
  /** 小寫英數與連字號，在同一種排法裡不重複。 */
  key: string
  label: Text
  /** `group`：放進各群組的右鍵選單；`overview`：放進排法面板。 */
  scope: 'group' | 'overview'
  /** 也放在工具列；只適用 `overview`。 */
  bar?: true
  /** 只在編輯版面時顯示。 */
  edit?: true
}

/** 選項的文字：直接寫文字、直接寫各種語言，或寫語言檔的代號。 */
export type Words = string | Text | { key: string }

export interface Choice {
  id: string
  name: Words
  /** 選中時顯示在下方的一句說明。 */
  note?: Words
  /** 16 x 16 的 SVG path，用線條畫。每一項都有時，只顯示圖示。 */
  icon?: string
}

/** 主程式只依宣告畫出選項並存檔，不認得它們的意思。寫法和裝置插件的設定頁相同。 */
export type Option = {
  /** 存檔用，在同一種排法裡不重複。 */
  id: string
  name: Words
  /** 顯示在名稱下方的說明。 */
  note?: Words
  /** 排法面板一定會列出選項；`true` 也放在工具列，`edit` 只在編輯版面時放。放不下時先收起來。 */
  bar?: true | 'edit'
  /** 不列在任何地方，由自己畫的排法用 `setOption` 改，例如拖曳邊線調整的寬度。 */
  hidden?: true
  /** 其他選項是這些值時才列出來，例如 `{ direction: 'vertical' }`。沒列出來的仍保留原本的值。 */
  when?: Record<string, OptionValue>
} & (
  | { type: 'choice'; items: Choice[]; default: string }
  | { type: 'switch'; default: boolean }
  /** 最多 `maxLength` 個字，預設 1000。 */
  | { type: 'text'; default: string; maxLength?: number }
  | {
      type: 'number'
      min: number
      max: number
      /** 從 `min` 開始，每一格差多少；預設 1。 */
      step?: number
      /** 有 `auto` 時可以是 `'auto'`。 */
      default: number | 'auto'
      /** 可以改成自動，值是 `'auto'`；內容是勾選框的文字。 */
      auto?: Words
      /** 接在數字後面，例如 `px`。 */
      unit?: Words
      /** 自動時，拉桿從畫面上量到的推桿高度或寬度開始；沒寫時從最小值開始。 */
      measure?: Measure
    }
)

/** 可以從畫面上量到的大小。 */
export type Measure = 'faderHeight' | 'faderWidth'

export type OptionValue = string | boolean | number

export type Direction = 'vertical' | 'horizontal'

/** 直向推桿、橫向推桿，以及只有一行的總輸出 (折疊後只顯示總輸出的群組才有)。 */
export type Form = 'strips' | 'rows' | 'line'

export interface Size {
  width: number
  height: number
}

export interface Sizes {
  /** 再小就放不下或不能操作。 */
  min: Size
  /** 剛好放得下內容。第一次呼叫時高度是估計值，第二次是實際量到的。 */
  natural: Size
  /** 所有推桿縮窄但名稱、數值與按鈕仍看得清楚時，最窄的寬度，在 `min.width` 與 `natural.width` 之間。橫向，或使用者固定了寬度時，和 `natural.width` 相同。 */
  snug: number
  /** 高度再大也只是多出空白。寬度沒有上限，是很大的數字。 */
  max: Size
}

export interface Input {
  /** 看得到的區域，單位都是 px。 */
  area: Size
  /** 群組之間的間距。 */
  gap: number
  /** 已經補上預設值並檢查過。 */
  options: Record<string, OptionValue>
  /** 依輸出的順序，不含隱藏的群組。 */
  groups: Group[]
  /** 這個插件上次替整個排法存的內容；看不懂時要自行補上合理的結果。 */
  shared: Json | null
  /** 自訂按鈕區需要的大小：最窄的寬度，以及固定的高度。沒有按鈕，或沒有宣告 `pads` 時是 null。 */
  pads: Size | null
}

/** 挑選推桿時還不知道大小，才不會大小決定推桿、推桿又決定大小。 */
export interface SelectInput extends Pick<Input, 'options' | 'shared'> {
  groups: Omit<Group, 'forms' | 'openForms' | 'shown'>[]
}

export interface Group {
  id: string
  /** 使用者折疊了這個群組。不能折疊的固定是 true。 */
  folded: boolean
  /** 能不能折疊與展開：除了總輸出，還有其他推桿，包含編輯版面時看得到的隱藏推桿。 */
  foldable: boolean
  /** 依畫面順序，包含總輸出。折疊時仍列出全部，不含使用者隱藏的。 */
  faders: Fader[]
  /** 目前顯示哪些推桿：`select` 挑選的，沒有挑選時是預設的。 */
  shown: string[]
  /** 這個群組可以用的呈現方式，大小依顯示的推桿計算。`strips` 與 `rows` 一定有。 */
  forms: Partial<Record<Form, Sizes>>
  /**
   * 展開並顯示全部推桿時的大小，用來預留位置；高度是估計值，沒有 `line`。
   * 折疊的群組才有，展開的看 `forms`。不能展開的和 `forms` 相同。
   */
  openForms?: Partial<Record<Form, Sizes>>
  /** 這個插件上次替它存的內容；看不懂時要自行補上合理的結果。 */
  data: Json | null
}

/** 一支推桿的狀態。只有開關類的，沒有音量：音量一直在變，版面不能跟著跳動。 */
export interface Fader {
  id: string
  /** 這個群組的總輸出。 */
  master: boolean
  muted: boolean
  soloed: boolean
  /** 程式目前沒有執行。 */
  idle: boolean
  /** 裝置或來源目前不在。 */
  missing: boolean
}

export interface Box extends Size {
  x: number
  y: number
  form: Form
}

export interface Result {
  /** 整體高度，超過區域就捲動。 */
  height: number
  /** 以群組的 `id` 為鍵，每個群組都要有。 */
  boxes: Record<string, Box>
  /** 編輯時要畫的格線：把寬度平分成幾欄，以及每列多高；欄與列之間都隔著 `gap`。 */
  guides?: { columns: number; rowHeight: number }
  /**
   * 目前不能移動與縮放的原因，例如視窗太窄；可以操作時不寫。
   * 編輯時主程式顯示這段文字並收起移動與縮放的操作，`change` 不會收到 `move`、`resize` 與 `step`。
   */
  locked?: Text
  /** 把群組分成幾區，外框與標題由主程式畫。 */
  sections?: Section[]
  /** 在刻意空著的地方畫一段說明，例如全部折疊時告訴使用者怎麼展開；不需要時不寫。 */
  note?: Note
  /** 宣告 `pads: 'own'` 時，自訂按鈕區放在哪裡；不可以和群組、區塊或說明重疊。沒寫就不顯示。 */
  pads?: Size & { x: number; y: number }
}

/** 上方 28px 是標題，群組放在標題下面；每個群組要完全在區塊裡面或完全在外面。 */
export interface Section extends Size {
  /** 在同一個結果裡不重複。 */
  id: string
  title: Text
  x: number
  y: number
}

/** 置中的淡色文字，放不下時換行。沒有外框，也不能點；不可以和群組或區塊重疊。 */
export interface Note extends Size {
  text: Text
  x: number
  y: number
}

export type Action =
  /** 群組左上角想放的位置。 */
  | { kind: 'move'; id: string; x: number; y: number }
  | { kind: 'resize'; id: string; width: number; height: number }
  /** 用鍵盤移動一格；`resize` 是調整大小。 */
  | { kind: 'step'; id: string; dx: -1 | 0 | 1; dy: -1 | 0 | 1; resize: boolean }
  | { kind: 'direction'; id: string; direction: Direction }
  /** 使用者要折疊或展開這個群組；目前的狀態見 `folded`。不能折疊的群組不會收到。 */
  | { kind: 'toggle'; id: string }
  /** 排法自己的動作；`group` 範圍的才有 `id`。 */
  | { kind: 'action'; key: string; id?: string }

export interface Change {
  /** 只列有改變的群組，每個最多 2 KB；null 是清掉。 */
  data?: Record<string, Json | null>
  /** 整個排法共用的內容，最多 16 KB；沒有改變就不給，null 是清掉。 */
  shared?: Json | null
  /** 要換順序時才給，必須是同一批群組。 */
  order?: string[]
  /** 只列要折疊或展開的群組；要宣告 `edit.toggle` 才能用。不能折疊的會略過。 */
  folded?: Record<string, boolean>
}
