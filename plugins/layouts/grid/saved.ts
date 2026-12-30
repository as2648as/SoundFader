/**
 * 自由擺放存的內容。直向與橫向各一份，單位是格；格式也寫在 docs/ai-operations.md。
 *
 * 內容可能來自別的版本或被改過，所以每個欄位都要檢查，缺少的當成沒有存過。
 */
import type { Direction, Form, Group, Input } from '../../../ui/layout-plugins/api.ts'
import { COLUMNS, type Cells } from './cells.ts'

const VERSION = 1
/** 再下面就捲不到，也避免壞掉的內容讓畫面變得非常長。 */
export const MOST_ROWS = 400
const MOST_TURNS = 2 ** 40

/** 同一個群組展開與折疊的大小分開記。 */
export type Shape = 'strips' | 'rows' | 'strips-folded' | 'rows-folded'
const SHAPES: readonly Shape[] = ['strips', 'rows', 'strips-folded', 'rows-folded']

/** 使用者拉過的大小；沒有拉過的方向是 null，依內容決定。 */
export type Drawn = readonly [w: number | null, h: number | null]

/** 一個群組在一個方向的排列。 */
export interface Arrangement {
  /** 位置與當時看到的大小；`w`、`h` 沒有存時是 null。只換過方向的群組沒有位置。 */
  at: { x: number; y: number; w: number | null; h: number | null } | null
  /** 第幾次調整時存的；位置重疊時較新的優先。 */
  turn: number
  /** 單獨選的呈現方式；沒有選時跟著狀態列的方向。 */
  form: Extract<Form, 'strips' | 'rows'> | null
  drawn: Partial<Record<Shape, Drawn>>
}

export const NOTHING: Arrangement = { at: null, turn: 0, form: null, drawn: {} }

type Fields = Record<string, unknown>
const fieldsOf = (value: unknown): Fields =>
  typeof value === 'object' && value !== null && !Array.isArray(value) ? (value as Fields) : {}

/** 限制在範圍內的整數；不是數字時是 null。 */
const integer = (value: unknown, low: number, high: number): number | null =>
  typeof value === 'number' && Number.isFinite(value) ? Math.min(high, Math.max(low, Math.round(value))) : null

const known = (value: unknown): Fields => {
  const fields = fieldsOf(value)
  return fields.version === VERSION ? fields : {}
}

export function readGroup({ data }: Pick<Group, 'data'>, direction: Direction): Arrangement {
  const saved = fieldsOf(known(data)[direction])
  const w = integer(saved.w, 1, COLUMNS)
  const x = integer(saved.x, 0, COLUMNS - (w ?? 1))
  const y = integer(saved.y, 0, MOST_ROWS)
  const drawn: Partial<Record<Shape, Drawn>> = {}
  for (const shape of SHAPES) {
    const size = fieldsOf(saved.sizes)[shape]
    if (Array.isArray(size)) drawn[shape] = [integer(size[0], 1, COLUMNS), integer(size[1], 1, MOST_ROWS)]
  }
  return {
    at: x === null || y === null ? null : { x, y, w, h: integer(saved.h, 1, MOST_ROWS) },
    turn: integer(saved.turn, 0, MOST_TURNS) ?? 0,
    form: saved.form === 'strips' || saved.form === 'rows' ? saved.form : null,
    drawn,
  }
}

/** 換掉一個方向的排列，另一個方向維持原樣；null 是清掉。兩個方向都沒有時整份清掉。 */
export function writeGroup({ data }: Pick<Group, 'data'>, direction: Direction, next: Arrangement | null) {
  const { version: _, [direction]: __, ...others } = known(data)
  if (next === null) return Object.keys(others).length === 0 ? null : json({ version: VERSION, ...others })
  const { at, turn, form, drawn } = next
  return json({
    version: VERSION,
    ...others,
    [direction]: { ...at, turn, ...(form && { form }), ...(Object.keys(drawn).length > 0 && { sizes: drawn }) },
  })
}

export interface Shared {
  /** 最後一次調整。 */
  turn: number
  /** 各方向最後一次重新開始；之前存的位置不再使用，包含當時隱藏的群組。 */
  reset: Record<Direction, number>
}

export function readShared({ shared }: Pick<Input, 'shared'>): Shared {
  const { turn, reset } = known(shared)
  const at = (direction: Direction) => integer(fieldsOf(reset)[direction], 0, MOST_TURNS) ?? 0
  return { turn: integer(turn, 0, MOST_TURNS) ?? 0, reset: { vertical: at('vertical'), horizontal: at('horizontal') } }
}

export const writeShared = ({ turn, reset }: Shared) => json({ version: VERSION, turn, reset })

/** 存檔的型別只接受 JSON；上面組出來的都是。 */
const json = (value: object) => value as NonNullable<Group['data']>

/** 位置補上缺少的大小，並留在格線內。 */
export function complete({ x, y, w, h }: NonNullable<Arrangement['at']>, size: Pick<Cells, 'w' | 'h'>): Cells {
  const width = w ?? size.w
  return { x: Math.min(x, COLUMNS - width), y, w: width, h: h ?? size.h }
}
