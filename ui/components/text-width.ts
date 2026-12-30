/** 不必畫出來就知道文字多寬，排列前要先算需要的大小。 */
let context: CanvasRenderingContext2D | undefined

const known = new Map<string, number>()
const MOST_KNOWN = 1000

/** 14px 的文字寬度，字型和畫面相同；無條件進位。 */
export function textWidth(text: string, weight: 600 | 700): number {
  const key = `${weight} ${text}`
  const before = known.get(key)
  if (before !== undefined) return before
  if (!context) {
    context = document.createElement('canvas').getContext('2d')!
  }
  context.font = `${weight} 14px ${getComputedStyle(document.documentElement).fontFamily}`
  const width = Math.ceil(context.measureText(text).width)
  if (known.size >= MOST_KNOWN) known.clear()
  known.set(key, width)
  return width
}
