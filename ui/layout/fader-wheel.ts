import { clampDb } from './fader.ts'

/** 往上到 0 dB 後，要停這麼久再滾才會超過。 */
const REST_MS = 300

/** 一支推桿的滾輪：不到 0.1 dB 的量先累積；往上經過 0 dB 時先停住，避免不小心放大音量。 */
export class FaderWheel {
  /** 往上滾到 0 dB 停住之後，最後一次往上滾的時間；沒有停住時是負無限大。 */
  #stoppedAt = -Infinity
  /** 還沒用到的 dB。 */
  #rest = 0

  /** 回傳這次滾動後的音量；停住或還不到 0.1 dB 時不變。`now` 是毫秒。 */
  next(level: number, change: number, now: number): number {
    if (change > 0 && level === 0 && now - this.#stoppedAt < REST_MS) {
      this.#stoppedAt = now
      return level
    }
    this.#stoppedAt = -Infinity
    const total = (this.#rest * change < 0 ? 0 : this.#rest) + change
    // 小數相加會有誤差，差一點點就滿 0.1 時要算滿
    const moved = Math.trunc(total * 10 + Math.sign(total) * 1e-6) / 10
    this.#rest = total - moved
    if (moved === 0) return level
    if (level < 0 && clampDb(level + moved) >= 0) {
      this.#stoppedAt = now
      this.#rest = 0
      return 0
    }
    return level + moved
  }
}
