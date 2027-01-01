/** 滾輪一格的像素；觸控板會送出很多更小的量。 */
const NOTCH = 100

/** 這次滾動了幾格，往下是正的，一次最多一格。按住 Shift 時瀏覽器會改成左右捲動。 */
export function notchesOf({ deltaX, deltaY, deltaMode }: Pick<WheelEvent, 'deltaX' | 'deltaY' | 'deltaMode'>): number {
  const delta = deltaY || deltaX
  return deltaMode === 0 ? Math.min(1, Math.max(-1, delta / NOTCH)) : Math.sign(delta)
}
