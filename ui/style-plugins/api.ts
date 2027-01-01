/**
 * 推桿樣式的插件接口，第 1 版。說明與範例見 docs/style-plugins.md。
 *
 * 樣式有「完整」與「精簡」兩種形式，至少提供一種；每種形式是一個 Svelte 元件，加上需要的大小。
 * 樣式說明自己會什麼，不會的由主程式補上。元件只畫外觀：狀態從 `channel` 讀，操作由主程式透過 `controls` 放到元件的元素上。
 */
import type { Component } from 'svelte'
import type { Attachment } from 'svelte/attachments'
import type { Option, OptionValue, Text } from '../layout-plugins/api.ts'

export type { Option, OptionValue, Text }

export interface FaderStyle {
  api: 1
  /** 小寫英數與連字號，存檔用，發布後不可更改。 */
  id: string
  name: Text
  /** 34 x 22 的 SVG path，顯示在選樣式的地方；沒寫時用共用的圖。 */
  icon?: string
  /** 主程式依宣告畫出選項；格式和排法相同，另外可以寫 `preview`。 */
  options?: StyleOption[]
  /** 樣式頁的預覽可以切換的狀態，接在「正常」後面；沒寫時只有「正常」。 */
  previews?: Preview[]
  /**
   * 完整形式有沒有獨奏按鈕。`button`：`channel.hasSolo` 時放上 `controls.solo`；
   * `none`：不支援，獨奏中由主程式在推桿上標出 S，按下就解除。
   */
  solo: 'button' | 'none'
  /** 主畫面的一支推桿。沒有時由主程式的基本樣式代替，選擇時標示「只有精簡」。 */
  full?: FullForm
  /** 給清單這類小空間，只有音量。沒有時用主程式的小旋鈕。 */
  compact?: CompactForm
}

export interface FullForm {
  /** 需要多大。只能依傳入的內容計算，排列群組時會執行很多次。 */
  size(shape: Shape): SizeRange
  /** 直向與橫向都要能畫，方向由排法決定。 */
  component: Component<FaderStyleProps>
}

/**
 * 只有音量：一定要放上 `controls.fader`，而且看得出靜音。名稱、靜音按鈕與選單由排法負責。
 * `channel.place` 是 `compact`，`channel.horizontal` 固定是 true。
 */
export interface CompactForm {
  /** `min` 不能超過 64 x 28，清單的一列才留得下。實際拿到的大小在 `min` 與 `natural` 之間。 */
  size: SizeRange
  component: Component<FaderStyleProps>
}

/** `preview`：改這個選項時，預覽切到哪一個狀態；內容是 `previews` 的 `key`。 */
export type StyleOption = Option & { preview?: string }

/** 預覽是一支推桿和一支總輸出。這裡只寫要改變的部分，不影響實際的音量。 */
export interface Preview {
  /** 小寫英數與連字號，在同一種樣式裡不重複。 */
  key: string
  name: Text
  fader?: PreviewState
  master?: PreviewState
}

export interface PreviewState {
  muted?: boolean
  soloed?: boolean
  disabled?: boolean
  idle?: boolean
  absent?: boolean
  /** 推桿的音量，單位 dB。 */
  db?: number
  /** 音量表固定的電平，單位 dBFS，大於 0 就是過載；沒寫時沒有聲音。 */
  sound?: number
}

/**
 * 完整的推桿放在哪裡：單一輸出 (空間最大)、總覽的群組，或折疊後只剩總輸出的群組。
 * `line` 是更矮的一行，只有橫向。
 */
export type FullPlace = 'single' | 'group' | 'folded' | 'line'

/** `compact` 是精簡形式。 */
export type Place = FullPlace | 'compact'

export interface Shape {
  master: boolean
  horizontal: boolean
  place: FullPlace
  /** 標題只顯示圖示，不顯示名稱。 */
  iconOnly: boolean
  /** 橫向的名稱欄需要多寬 (px)；同一個畫面的每一列都相同，太長的名稱會省略。直向是 0。 */
  titleWidth: number
  /** 同一組有獨奏按鈕，橫向的每一列都要留位置。 */
  soloSpace: boolean
  /** 使用者固定的「推桿高度」；直向是操作區的高度，橫向是整列的高度。null 是自動。 */
  fixed: number | null
}

export interface SizeRange {
  /** [寬, 高]，單位 px。再小就放不下或不能操作。 */
  min: [width: number, height: number]
  /** 所有內容都完整顯示。高度和 `min` 相同時，主程式不會把它拉高。 */
  natural: [width: number, height: number]
}

export interface FaderStyleProps {
  /** 只能讀取；改變時元件會自動更新。 */
  channel: Channel
  controls: Controls
  meter: Meter
  /** 目前的選項，已經補上預設值並檢查過。 */
  options: Record<string, OptionValue>
}

/** 一支推桿目前的狀態。 */
export interface Channel {
  title: string
  icon: { path: string } | { image: string }
  titleStyle: 'text' | 'icon' | 'both'
  /** 同一組有推桿同時顯示圖示與名稱，標題都要留兩行高才會對齊。只有直向會用到。 */
  twoLines: boolean
  color: string
  /** 群組的總輸出。 */
  master: boolean
  horizontal: boolean
  /** `folded` 與 `line` 橫向時，名稱已經在群組標題，不必再畫。 */
  place: Place

  /** 推桿的位置，0 (最底) 到 1 (最頂)，已套用推桿的曲線。 */
  position: number
  /** 0 dB 的位置。 */
  zero: number
  /** 推桿最高到哪裡；1 是整段都能用。 */
  reach: number
  /** 刻度的位置，不含 0 dB。 */
  ticks: number[]
  /** 已格式化的 dB；沒有綁定來源時是說明文字。 */
  level: string
  /** 各聲道分開畫時，要畫哪些聲道。 */
  lanes: number[]

  hasMute: boolean
  /** 總輸出沒有獨奏，使用者也可以在設定關掉。 */
  hasSolo: boolean
  /** 同一組的其他推桿有獨奏按鈕；橫向時總輸出也要留位置，各列才會對齊。 */
  soloSpace: boolean
  muted: boolean
  soloed: boolean
  /** 實際沒有聲音：自己靜音、總靜音，或被獨奏排除。 */
  silent: boolean
  /** 取樣峰值大於 0 dBFS；不代表已經削波。 */
  overload: boolean
  /** 目前不能操作。 */
  disabled: boolean
  /** 程式目前沒有執行。 */
  idle: boolean
  /** 裝置或來源不在，或是編輯版面時列出的隱藏推桿；內建樣式把外框畫成虛線。 */
  absent: boolean
  /** 滑鼠在操作區上。 */
  hovered: boolean
  dragging: boolean
}

/**
 * 用 `{@attach controls.fader}` 放到自己的元素上，就有完整的操作與無障礙資訊。
 *
 * - `title`：開啟選單，編輯版面時改成選取。
 * - `level`：輸入數值。元素裡只放 `channel.level` 的文字，主程式會換成輸入框，沿用元素的字型、顏色與對齊。
 * - `fader`：拖曳、滾輪、鍵盤與雙擊。拖曳的行程是元素扣掉 padding 的長度；
 *   需要不同的長度時，在元素的 CSS 寫 `--drag-length: 160px`，這時往上與往右拖都是變大，適合旋鈕。
 * - `mute`、`solo`：建議用 `<button>`。
 *
 * 編輯版面時，除了 `title` 都沒有作用，外觀不變。
 */
export type Controls = Record<'title' | 'level' | 'fader' | 'mute' | 'solo', Attachment<HTMLElement>>

/** 電平的更新每秒最多 30 次，直接改元素，不經過 Svelte。 */
export interface Meter {
  /** 蓋住沒有聲音的部分。元素要蓋滿整條音量表，主程式依方向縮放它。 */
  cover: Attachment<HTMLElement>
  /** 移到最高點的峰值線。元素要和音量表一樣長，線畫在上緣 (橫向是右緣)。 */
  peak: Attachment<HTMLElement>
  /** 自己決定電平改變時要做什麼；`level` 是 0 到 1，放上時先呼叫一次。只能改不影響版面的樣式，例如 transform 與 opacity。 */
  watch: <E extends Element>(change: (level: number, element: E) => void) => Attachment<E>
  /**
   * 持續變化的效果，例如靜音鈕的明暗；`time` 是毫秒。不可用 CSS 的無限動畫，會多用好幾倍的 CPU。
   * 效果停止，或系統關閉動畫時收到 null，要恢復原狀。
   */
  animate: <E extends Element>(change: (time: number | null, element: E) => void) => Attachment<E>
  /**
   * 單一聲道的電平，或換一把尺。`fader` (預設) 和推桿的刻度相同，`linear` 是 -60 到 0 dBFS 平均分配，和內建的音量表不同。
   */
  of: (part: { lane?: number; scale?: 'fader' | 'linear' }) => Meter
}

/** 建置後的樣式：元件連同它自己的 Svelte 包成 `mount`，所以不受主程式的 Svelte 版本影響。 */
export interface ReadyStyle extends Omit<FaderStyle, 'full' | 'compact'> {
  full?: Ready<FullForm>
  compact?: Ready<CompactForm>
}

export type Ready<Form extends { component: unknown }> = Omit<Form, 'component'> & {
  mount(target: HTMLElement, props: FaderStyleProps, onerror: (error: unknown) => void): Mounted
}

export interface Mounted {
  /** 返回時畫面已經更新。 */
  update(props: Pick<FaderStyleProps, 'channel' | 'options'>): void
  unmount(): void
}
