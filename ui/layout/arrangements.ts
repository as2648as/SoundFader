/**
 * 總覽的排列接口。每一種排列都是同樣形狀的純函式，只算出各群組的位置與大小，不碰推桿與音量。
 * 傳入與傳回都能轉成 JSON，畫面不必知道目前是哪一種。
 */
import { arrangeAuto, arrangeColumns } from './arrange-flow.ts'

export interface Size {
  width: number
  height: number
}

export interface Rect extends Size {
  x: number
  y: number
}

/** 一個群組需要多大，由畫面提供。 */
export interface GroupBox {
  id: string
  direction: 'vertical' | 'horizontal'
  /** 只剩總輸出。 */
  folded: boolean
  min: Size
  /** 剛好放得下內容的大小。 */
  natural: Size
  /** 再大也用不到的大小。 */
  max: Size
}

export interface ArrangeInput {
  width: number
  /** 看得到的高度，排列可以把群組拉高填滿；null 是推桿高度由使用者固定，維持群組自己的高度。 */
  height: number | null
  gap: number
  align: 'left' | 'center' | 'right'
  /** 使用者指定每列幾組；null 是自動。 */
  columns: number | null
  /** 依輸出的順序。 */
  groups: GroupBox[]
}

export interface Arranged {
  /** 以群組的代號為鍵。 */
  boxes: Record<string, Rect>
  height: number
}

export interface Arrangement {
  arrange: (input: ArrangeInput) => Arranged
}

/** 內建的排列。新增一種時在這裡登記，不必改推桿與群組。 */
const ARRANGEMENTS = {
  auto: { arrange: arrangeAuto },
  columns: { arrange: arrangeColumns },
} satisfies Record<string, Arrangement>

export const arrangementFor = (columns: number | null): Arrangement =>
  columns === null ? ARRANGEMENTS.auto : ARRANGEMENTS.columns
