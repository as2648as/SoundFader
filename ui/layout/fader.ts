export const MIN_DB = -60
export const MAX_DB = 12

/** 推桿曲線：越接近 0 dB 行程越長，常用範圍才好微調。[dB, 位置] */
const CURVE = [
  [-60, 0],
  [-40, 0.12],
  [-20, 0.34],
  [-10, 0.52],
  [0, 0.75],
  [12, 1],
] as const

function interpolate(value: number, from: 0 | 1, to: 0 | 1): number {
  for (let i = 1; i < CURVE.length; i++) {
    const [low, high] = [CURVE[i - 1], CURVE[i]]
    if (value <= high[from]) {
      return low[to] + ((value - low[from]) / (high[from] - low[from])) * (high[to] - low[to])
    }
  }
  return CURVE[CURVE.length - 1][to]
}

/** dB 換成 0 (最底) 到 1 (最頂) 的位置。 */
export const positionOf = (db: number) => interpolate(Math.max(MIN_DB, db), 0, 1)

export const dbAt = (position: number) => interpolate(Math.min(1, Math.max(0, position)), 1, 0)

/** 套用上下限並取到 0.1 dB；最底視為 -∞。 */
export function clampDb(db: number, max = MAX_DB): number {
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

/** 每 6 dB 一條；-36 以下太密，改成每 12 dB。 */
export const TICKS = [12, 6, -6, -12, -18, -24, -30, -36, -48]

/** 刻度畫成背景，不替每條線建立元素。 */
export function tickBackground(horizontal: boolean): string {
  const line = 'linear-gradient(rgb(190 205 235 / 0.22), rgb(190 205 235 / 0.22))'
  return TICKS.map((db) => {
    const place = `${((horizontal ? positionOf(db) : 1 - positionOf(db)) * 100).toFixed(2)}%`
    return `${line} ${horizontal ? `${place} 0 / 1px 100%` : `0 ${place} / 100% 1px`} no-repeat`
  }).join(', ')
}
