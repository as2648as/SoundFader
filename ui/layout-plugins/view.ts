/**
 * 自己畫整個主畫面的排法，以及它和核心溝通的接口，第 1 版。只算位置的排法見 api.ts。
 *
 * 只有型別，插件用 `import type` 匯入。排法可以用任何框架寫：主程式只呼叫 `mount`，
 * 之後的資料、操作與零件都從 `host` 取得。
 */
import type { Component } from 'svelte'
import type { Fn, Path } from '../state/api.ts'
import type { Meter } from '../style-plugins/api.ts'
import type { ActionItem, Direction, Json, LayoutPlugin, Look, Option, OptionValue, Text } from './api.ts'

/** `run` 執行的功能，和自訂按鈕的「功能」是同一種格式。 */
export type { Fn, Item, Path } from '../state/api.ts'

/** 用 Svelte 寫的排法；打包時會包成 {@link ReadyView}。 */
export interface ViewLayout {
  api: 1
  /** 小寫英數與連字號，存檔用，發布後不可更改。 */
  id: string
  name: Text
  /** 34 x 22 的 SVG path，用填滿的方式畫。 */
  icon: string
  /** 主程式依宣告畫出選項，不認得它們的意思。 */
  options?: Option[]
  /** 排法自己的動作；觸發時呼叫 `act`。 */
  actions?: ActionItem[]
  /** `own`：自訂按鈕區由排法用 `pads` 零件放；沒寫時主程式放在下方。 */
  pads?: 'own'
  /** `own`：推桿的外觀由排法自己畫，不用使用者選的推桿樣式；寫了排法面板就不列出推桿樣式。 */
  faders?: 'own'
  /** 會依 `folded` 顯示輸出；寫了右鍵選單才有折疊與展開，跳到折疊的輸出時也會先展開。 */
  folds?: true
  /** `content`：放在高度可以改變的地方 (例如系統匣的小面板) 時，照內容的高度。沒寫時填滿整個高度；主畫面一律填滿。 */
  height?: 'content'
  /** 排法出錯，或顯示不了要跳到的推桿時，主程式改用備用的排法；用這個決定那時推桿怎麼畫。沒寫時用橫向。 */
  look?(options: Record<string, OptionValue>): Look
  /** 也可以匯出 `reveal` 與 `act`，見 {@link MountedView}。 */
  component: Component<ViewProps>
}

/** 主程式認得的樣子。不使用 Svelte 時直接寫成這樣。 */
export interface ReadyView extends Omit<ViewLayout, 'component'> {
  /** 畫進 `target`，它佔滿標題列與狀態列之間。返回時畫面要已經出現。 */
  mount(target: HTMLElement, props: ViewProps, onerror: (error: unknown) => void): MountedView
}

export interface ViewProps {
  host: Host
  /** 目前的選項，已經補上預設值並檢查過。 */
  options: Record<string, OptionValue>
}

export interface MountedView {
  /** `host` 的資料或選項改變時呼叫。沒有改變的部分和上一次是同一個物件，可以用 `===` 比較。 */
  update(props: ViewProps): void
  /** 移除時呼叫。零件與音量表由主程式清除，自己加的計時器與監聽要自己清除。 */
  unmount(): void
  /** 從訊息跳到這支推桿：讓它出現在畫面上，做不到時傳回 false。 */
  reveal?(id: string): boolean
  /** 使用者執行了 `actions` 宣告的動作；`group` 範圍的才有 `id`。 */
  act?(key: string, id?: string): void
  /** 這個動作現在有沒有作用；false 時不列在選單。沒寫時一律列出。 */
  can?(key: string, id?: string): boolean
}

/** 只能讀取，不可修改；每次讀取都是目前的內容。 */
export interface HostState {
  /** 目前的介面語言；自己的文字要依它顯示。 */
  readonly language: keyof Text
  /** 輸出，依使用者的順序。編輯版面時也列出隱藏的，排在最後。 */
  readonly groups: readonly GroupState[]
  /** 目前選到的輸出；沒有任何輸出時是 null。 */
  readonly selected: string | null
  /**
   * 主要輸出，例如 Windows 的預設輸出；`option` 是用來換成別的輸出的選項，沒有插件標示時是 null。
   * 系統匣的圖示調整的也是它。沒有任何輸出可以當主要輸出時是 null。
   */
  readonly main: { readonly group: string; readonly option: string | null } | null
  readonly faders: Readonly<Record<string, FaderState>>
  readonly pads: readonly PadState[]
  /** 可以用 `run` 操作的項目，和自訂按鈕能用的相同。 */
  readonly options: readonly OptionState[]
  readonly switches: readonly SwitchState[]
  readonly commands: readonly CommandState[]
  readonly editing: {
    readonly active: boolean
    /** 側欄正在編輯的推桿、輸出或按鈕。 */
    readonly selected: string | null
  }
  /** 這種排法用 `save` 存的內容；沒有時是 null。看不懂時要自行補上合理的結果。 */
  readonly data: Json
}

export interface GroupState {
  readonly id: string
  readonly name: string
  /** 省略結尾的括號，給空間小的地方使用。 */
  readonly shortName: string
  readonly icon: IconState
  /** 使用者要標題顯示名稱、圖示或兩者。 */
  readonly titleStyle: 'text' | 'icon' | 'both'
  /** 提供這個輸出的插件。 */
  readonly source: { readonly id: string; readonly name: string }
  readonly folded: boolean
  /** 能不能折疊與展開。只有總輸出的不能，`folded` 固定是 true，`fold` 也沒有作用。 */
  readonly foldable: boolean
  /** 使用者隱藏了；只有編輯版面時會列出。 */
  readonly hidden: boolean
  /** 裝置停止、已移除，或插件沒有連線。 */
  readonly offline: boolean
  /** 有哪些推桿，依使用者的順序，包含總輸出。 */
  readonly faders: readonly string[]
  /** 總輸出的推桿；有些輸出沒有。 */
  readonly master: string | null
  /** 目前選到這個裝置的選項，例如預設輸出；是 `HostState.options` 的代號。 */
  readonly badges: readonly string[]
  /** 內建畫面直接顯示在標題的選項；是 `HostState.options` 的代號。 */
  readonly options: readonly string[]
}

/** 插件提供的一個項目。 */
interface Provided {
  readonly id: string
  readonly name: string
  /** 提供它的插件。 */
  readonly source: { readonly id: string; readonly name: string }
  /** 目前不能操作。 */
  readonly disabled: boolean
}

/** 從幾個項目選一個：`run({ type: 'set', until: 'stay', items: [{ option: id, item }] })`。 */
export interface OptionState extends Provided {
  /** 給空間小的地方使用；沒有另外提供時和 `name` 相同。 */
  readonly shortName: string
  /** 屬於哪些輸出或推桿；空的是整個插件共用。 */
  readonly targets: readonly string[]
  /** 不含使用者隱藏的，但一定有目前使用的。 */
  readonly items: readonly OptionItemState[]
  /** 目前是哪一個項目；null 是還沒讀到。剛改變、還沒確認時是新的。 */
  readonly value: string | null
  /** 目前的項目代表關閉，或還沒讀到；標籤改顯示選項的名稱時用。 */
  readonly off: boolean
  /** 只取形狀的小圖示，顏色由排法決定；沒有提供，或還沒取得時是 null。 */
  readonly icon: IconState | null
  /** 要用強調的顏色標示，例如預設輸出。 */
  readonly accent: boolean
  /** 軟體還在切換。 */
  readonly pending: boolean
  /** 要再執行一次才會確認。 */
  readonly risky: boolean
}

export interface OptionItemState {
  readonly id: string
  readonly name: string
  readonly shortName: string
  /** 代表關閉。 */
  readonly off: boolean
  /** 這一項代表的輸出，例如「預設輸出」的每一項是一個裝置；不代表特定輸出時是 null。 */
  readonly group: string | null
}

/** 開關：`run({ type: 'set', until: 'press', items: [{ switch: id, on: true }] })`，亮著時再執行一次就關閉。 */
export interface SwitchState extends Provided {
  /** null 是還沒讀到。 */
  readonly on: boolean | null
}

/** 執行一次的指令：`run({ type: 'command', command: id })`。 */
export interface CommandState extends Provided {
  /** 要再執行一次才會確認。 */
  readonly risky: boolean
  /** 按住時才有作用；`run` 執行後馬上放開，所以只適合放在自訂按鈕。 */
  readonly hold: boolean
}

/** 24 x 24 的 SVG path，或圖片的網址。 */
export type IconState = { readonly path: string } | { readonly image: string }

export interface FaderState {
  readonly id: string
  readonly group: string
  /** 輸出的總輸出。 */
  readonly master: boolean
  readonly name: string
  readonly icon: IconState
  readonly color: string
  /** 音量。最底是 -Infinity；null 是還沒讀到，或沒有綁定來源。 */
  readonly db: number | null
  readonly maxDb: number
  /** 推桿的位置，0 (最底) 到 1 (最頂)，已套用推桿的曲線。 */
  readonly position: number
  /** 已格式化的 dB；沒有綁定來源時是說明文字。 */
  readonly level: string
  /** null 是沒有靜音功能。 */
  readonly muted: boolean | null
  /** 有沒有獨奏；總輸出沒有，使用者也可以在設定關掉。 */
  readonly hasSolo: boolean
  readonly soloed: boolean
  /** 實際沒有聲音：自己靜音、總靜音，或被獨奏排除。 */
  readonly silent: boolean
  /** 任一個聲道過載，也就是取樣峰值大於 0 dBFS；不代表已經削波。 */
  readonly overload: boolean
  /** 目前不能操作。 */
  readonly disabled: boolean
  /** 程式目前沒有執行。 */
  readonly idle: boolean
  /** 裝置或來源不在。 */
  readonly missing: boolean
  readonly hidden: boolean
  /** 固定在這一格，不能換順序。 */
  readonly locked: boolean
}

/** 自訂按鈕，位置與大小的單位是格，一列 8 格。 */
export interface PadState {
  readonly id: string
  readonly x: number
  readonly y: number
  readonly w: number
  readonly h: number
  readonly text: string
  /** null 是沒有自訂顏色。 */
  readonly color: string | null
  readonly background: string | null
  /** 亮代表再按一次或放開會關掉；`none` 是這個功能不會亮。 */
  readonly lamp: 'none' | 'off' | 'half' | 'on'
  /** 亮著的部分含有靜音，燈號用紅色。 */
  readonly mutes: boolean
  /** 等再按一次才執行的是哪裡：空的是整顆按鈕，否則是選單的那一項；null 是沒有在等。 */
  readonly armed: Readonly<Path> | null
  readonly disabled: boolean
  /** 從幾個裡選一個的名稱：開著的選單，或按鈕本身的。 */
  readonly options: readonly string[]
  /** `options` 目前是第幾個；null 是都不符合。 */
  readonly current: number | null
  /** 按下會開啟選單，或選單正開著。 */
  readonly opensMenu: boolean
  /** 正在等人選。列出 `options`，選第 `index` 個時呼叫 `press(id, [...menu, index])`；再按一次按鈕就是不選。 */
  readonly menu: Readonly<Path> | null
  /** 正在等時間到；再按一次就停止。 */
  readonly waiting: boolean
}

/**
 * 核心接口。操作和內建畫面走同一條路：相同的音量上限、檢查與復原；不能做的操作不會執行，也不會拋出錯誤。
 * 編輯版面時 (`editing.active`)，音量、靜音、獨奏、自訂按鈕與 `run` 都沒有作用；`disabled` 不變。
 * 排法移除之後，所有操作都沒有作用。
 */
export interface Host extends HostState {
  setLevel(id: string, db: number): void
  /** 拖曳開始與結束；拖曳中不會被軟體回報的音量拉走。 */
  hold(id: string, held: boolean): void
  setMute(id: string, mute: boolean): void
  setSolo(id: string, solo: boolean): void

  /**
   * 按下自訂按鈕，按下時就呼叫，不必先看是哪一種功能。`at` 是選單的項目，見 `PadState.menu`。
   * `pad` 與 `pads` 零件自己會處理按下、放開與選單。
   */
  press(id: string, at?: Readonly<Path>): void
  /** 手放開時一定要呼叫，選單的項目也一樣。 */
  release(id: string): void

  /**
   * 執行一個功能，等於按一顆沒有畫面的按鈕然後馬上放開；內容相同就是同一顆，所以再執行一次就是再按一次。
   * 能做的事和自訂按鈕相同，格式也是同一種；要從選單選的不能用。
   * 有風險或要確認的，第一次只會由主程式提示使用者，3 秒內再執行同一個才算確認。
   */
  run(fn: Fn): void

  /** 選一個輸出。 */
  select(group: string): void
  fold(group: string, folded: boolean): void
  /** 移到同一種的另一個前面，null 是最後。只有編輯版面時可以換順序。 */
  reorder(kind: 'group' | 'fader', id: string, before: string | null): void

  /** 改自己宣告的選項。 */
  setOption(key: string, value: OptionValue): void
  /** 存自己的資料，最多 16 KB；null 是清掉。 */
  save(data: Json): void

  /** 開啟推桿或輸出的選單，位置是視窗座標。 */
  openMenu(id: string, x: number, y: number): void
  /** 把主畫面上的推桿或輸出捲到看得見的位置並閃動；不在畫面上時沒有作用。 */
  reveal(id: string): void
  /** 進入編輯版面；有寫 `id` 時選取那支推桿或輸出。在系統匣的小面板裡會叫出主視窗，在那裡編輯。 */
  edit(id?: string): void

  /** 推桿的位置 (0 到 1) 換成 dB，和內建的推桿用同一條曲線。 */
  dbAt(position: number): number
  /** 即時的電平，用法和推桿樣式相同：直接改元素，每秒最多 30 次。 */
  meter(id: string, direction?: Direction): Meter

  readonly parts: Parts
}

/**
 * 現成零件：主程式畫進插件的元素裡，之後自己更新。
 *
 * 元素出現後呼叫，內容改變時呼叫 `update`，移除時呼叫 `destroy`，所以不限定框架。
 * Svelte 用內建的轉換：`{@attach fromAction(host.parts.fader, () => ({ id, direction }))}`。
 */
export type Part<Props> = (element: HTMLElement, props: Props) => { update(props: Props): void; destroy(): void }

export interface Parts {
  /** 一支推桿，使用使用者選的樣式。完整的填滿元素，精簡的照樣式的大小。 */
  fader: Part<FaderPart>
  /** 只有操作與無障礙資訊，外觀自己畫。 */
  controls: Part<ControlsPart>
  /** 一個輸出的推桿。元素比內容高時，橫向的每一列會平均拉高。 */
  group: Part<GroupPart>
  /** 輸出的標題。沒有內容可以顯示時，元素是空的。 */
  title: Part<TitlePart>
  /** 好幾個輸出各自一張卡片，位置由只算位置的排法決定；元素是看得到的範圍，內容較高時由它捲動。 */
  cards: Part<CardsPart>
  /** 整個自訂按鈕區；沒有按鈕時，元素是空的。 */
  pads: Part<void>
  /** 單獨一顆自訂按鈕，填滿元素。 */
  pad: Part<{ id: string }>
  /** 編輯版面時用來拖曳換順序的把手；沒有在編輯時，元素是空的。 */
  grip: Part<GripPart>
  /**
   * 從這個元素把推桿拖到別的輸出，放下後由插件切換。插件讓它換到別的輸出時才能拖曳，點一下照常。
   * 完整的推桿與 `controls` 的 `title` 已經有。
   */
  drag: Part<{ id: string }>
  /**
   * 可以放下推桿的輸出。拖曳時元素有 `data-accepts`：`yes` 可以放下、`here` 是目前所在、`no` 不行；
   * 指著可以放下的時還有 `data-over`。主程式有基本的外觀，也可以自己畫。`controls` 的 `output`、`cards` 與有外框的 `group` 已經有。
   */
  drop: Part<{ id: string }>
  /** 一小塊圖示與文字，可以按；狀態列的小工具用它就和其他的一致。 */
  chip: Part<ChipPart>
  /** 會捲動的區域：和推桿的滾輪操作分開，捲軸也和主程式相同。捲動本身由元素的 CSS 決定。 */
  scroll: Part<ScrollPart>
  /**
   * 編輯版面的側欄開在這個元素裡，其他內容會讓出空間：寬的時候在右邊，窄的時候在下面。
   * 元素會變成由上往下排的 flex，也是名稱為 `content` 的容器。沒有放時，開在整個主畫面。
   */
  workspace: Part<void>
}

/** 推桿放在哪裡，樣式會依它調整大小：`single` 空間最大，`group` 是好幾個群組放在一起。 */
export type PartPlace = 'single' | 'group'

/**
 * `compact` 是樣式的精簡形式，只有音量，給清單這類小空間。它照樣式需要的大小顯示，不填滿元素，
 * 一定放得進 64 x 28。名稱、靜音、選單與獨奏的標示由排法自己放；右鍵會往上傳到排法的元素。
 */
export type FaderPlace = PartPlace | 'compact'

export interface FaderPart {
  id: string
  /** 預設是直向；精簡形式沒有作用。 */
  direction?: Direction
  /** 預設是 `group`。 */
  place?: FaderPlace
}

export interface ControlsPart {
  id: string
  direction?: Direction
  /**
   * `channel` 放在整支推桿的外框：右鍵選單、從訊息跳過來，以及換順序時的位置都看它。
   * 「對滑鼠指著的推桿靜音與獨奏」的快捷鍵也看它；沒有外框時，看滑鼠指著哪一個操作。
   * `output` 放在代表一個輸出的元素，`id` 是輸出：右鍵選單、放下推桿，以及編輯版面時拖曳或按 Alt + 方向鍵換順序；
   * 同一段的元素要在同一個上層元素裡。總輸出過載時有 `data-overload` 屬性，拖曳中有 `data-dragging`。
   * 其他的和推桿樣式的 `controls` 相同；拖曳中的 `fader` 有 `data-dragging` 屬性。
   */
  kind: 'channel' | 'output' | 'title' | 'level' | 'fader' | 'mute' | 'solo'
}

export interface CardsPart {
  /** 顯示哪些輸出，依使用者的順序排。 */
  groups: readonly string[]
  /** 決定位置與推桿怎麼畫，和只算位置的排法相同；同一個物件才不會重新建立。 */
  layout: Pick<LayoutPlugin, 'arrange' | 'look'>
  /** 傳給 `layout` 的選項。 */
  options: Record<string, OptionValue>
  /** 使用者按了標題的「收起」。 */
  onclose: (group: string) => void
}

export interface GroupPart {
  id: string
  direction?: Direction
  place?: PartPlace
  /** 加上外框與標題，並依使用者的折疊只顯示總輸出。 */
  framed?: boolean
  /** 只顯示這些推桿，依這個順序；預設是全部。 */
  faders?: readonly string[]
  /** 直向推桿的對齊，預設置中。 */
  align?: 'left' | 'center' | 'right'
  /** 固定推桿高度 (px)：直向是操作區，橫向是整列。null 是依空間調整。 */
  faderHeight?: number | null
  /** 固定直向推桿的寬度 (px)，總輸出會再寬一點。null 是依空間調整。 */
  faderWidth?: number | null
}

export interface TitlePart {
  id: string
  /** `options`：不要名稱與折疊的箭頭，只要裝置標籤與選項。 */
  only?: 'options'
}

export interface GripPart {
  id: string
  /** 推桿的方向；預設是直向。 */
  direction?: Direction
}

export interface ScrollPart {
  /** 還有內容的那一側淡出。 */
  fade?: boolean
}

export interface ChipPart {
  /** 16 x 16 的 SVG path，用線條畫。 */
  icon?: string
  text?: string
  /** 滑鼠指著時的說明；沒有文字時一定要寫。 */
  tip?: string
  /** `notice` 用輔助色，`warning` 用黃色。 */
  state?: 'normal' | 'notice' | 'warning'
  /** 按下時執行，和 `run` 相同。 */
  action?: Fn
  /** 按下時在旁邊開啟一塊內容，由這裡畫進 `element`；可以傳回關閉時要執行的程式。和 `action` 只能有一個。 */
  popup?: (element: HTMLElement) => (() => void) | void
}
