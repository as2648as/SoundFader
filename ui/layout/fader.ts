export const MIN_DB = -60
/** 沒有改過的最大音量，也是刻度頂端最低的位置。 */
export const DEFAULT_MAX_DB = 12
/** 使用者可以把最大音量設到多高，和核心檢查的相同。 */
export const HIGHEST_MAX_DB = 48

type Point = readonly [db: number, position: number]

/** 0 dB 以下的曲線：越接近 0 dB 行程越長，常用範圍才好微調。以刻度到 +12 時的整段行程為 1。 */
const BELOW: readonly Point[] = [
  [MIN_DB, 0],
  [-40, 0.12],
  [-20, 0.34],
  [-10, 0.52],
  [0, 0.75],
]
/** 0 dB 以上從哪裡開始、每 dB 多長；越高越省空間，常用範圍才不會變得太短。 */
const ABOVE = [
  [0, 0.25 / 12],
  [12, 0.125 / 12],
  [24, 0.0625 / 12],
] as const

const TICK_STEPS = [3, 6, 12, 24]
/** 兩條刻度至少離多遠，單位 px。 */
const TICK_GAP = 24

function curveTo(top: number): Point[] {
  const points = [...BELOW]
  let end = BELOW[BELOW.length - 1][1]
  for (const [index, [from, length]] of ABOVE.entries()) {
    if (from >= top) break
    const to = Math.min(top, ABOVE[index + 1]?.[0] ?? Infinity)
    end += (to - from) * length
    points.push([to, end])
  }
  return points.map(([db, position]) => [db, position / end])
}

function interpolate(curve: readonly Point[], value: number, from: 0 | 1, to: 0 | 1): number {
  for (let i = 1; i < curve.length; i++) {
    const [low, high] = [curve[i - 1], curve[i]]
    if (value <= high[from]) {
      return low[to] + ((value - low[from]) / (high[from] - low[from])) * (high[to] - low[to])
    }
  }
  return curve[curve.length - 1][to]
}

/** 推桿的刻度。所有推桿共用同一把，0 dB 才會對齊。 */
export class Scale {
  readonly top: number
  readonly #curve: readonly Point[]

  /** `top` 是最頂端的 dB，至少是 {@link DEFAULT_MAX_DB}。 */
  constructor(top: number) {
    this.top = Math.max(DEFAULT_MAX_DB, top)
    this.#curve = curveTo(this.top)
  }

  /** dB 換成 0 (最底) 到 1 (最頂) 的位置。 */
  positionOf = (db: number) => interpolate(this.#curve, Math.max(MIN_DB, db), 0, 1)

  dbAt = (position: number) => interpolate(this.#curve, Math.min(1, Math.max(0, position)), 1, 0)

  /**
   * 要畫刻度的 dB，不含 0；`length` 是行程幾 px。
   * 從 0 dB 往兩邊走：在那個位置挑夠寬的最小間隔，再標出這個間隔裡離上一條夠遠的下一個倍數。
   */
  ticks(length: number): number[] {
    const ticks: number[] = []
    for (const way of [1, -1]) {
      const isInside = (db: number) => (way > 0 ? db <= this.top : db > MIN_DB)
      let last = 0
      for (;;) {
        const isFar = (db: number) => Math.abs(this.positionOf(db) - this.positionOf(last)) * length >= TICK_GAP
        const step = TICK_STEPS.find((step) => isFar(last + way * step)) ?? TICK_STEPS[TICK_STEPS.length - 1]
        let next = way * (Math.floor(Math.abs(last) / step) + 1) * step
        while (isInside(next) && !isFar(next)) next += way * step
        if (!isInside(next)) break
        ticks.push(next)
        last = next
      }
    }
    return ticks
  }
}

/** 套用上下限並取到 0.1 dB；最底視為 -∞。 */
export function clampDb(db: number, max = Infinity): number {
  const value = Math.round(Math.min(max, Math.max(MIN_DB, db)) * 10) / 10
  return value <= MIN_DB ? -Infinity : value
}

export function formatDb(db: number): string {
  if (db <= MIN_DB) return '-∞'
  return (db > 0 ? '+' : '') + db.toFixed(1)
}

/** 看不懂的內容回傳 null。接受全形字、逗號小數點與結尾的 dB。 */
export function parseDb(input: string): number | null {
  const text = input
    .normalize('NFKC')
    .replace(/[−–]/g, '-')
    .replace(',', '.')
    .replace(/\s|dB$/gi, '')
  if (/^-(∞|inf)$/i.test(text)) return -Infinity
  return /^[+-]?(\d+\.?\d*|\.\d+)$/.test(text) ? Number(text) : null
}
