/** 往上到 0 dB 後，要停這麼久再滾才會超過。 */
const REST_MS = 300

/** 一支推桿的滾輪：往上經過 0 dB 時先停住，避免不小心放大音量。 */
export class FaderWheel {
  #raisedAt = -Infinity

  /** 回傳這次滾動後的音量；停住時不變。`now` 是毫秒。 */
  next(level: number, change: number, now: number): number {
    const isRaising = now - this.#raisedAt < REST_MS
    this.#raisedAt = change > 0 ? now : -Infinity
    if (change > 0 && level === 0 && isRaising) return level
    return level < 0 && level + change > 0 ? 0 : level + change
  }
}
