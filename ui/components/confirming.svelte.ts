/** 和核心相同：超過這段時間沒有再按，就要重新開始。 */
export const CONFIRM_MS = 3000

/** 記住哪個項目正在等待再按一次確認，時間到自動取消。 */
export class Confirming {
  id = $state<string | null>(null)
  #timer: ReturnType<typeof setTimeout> | undefined

  start(id: string) {
    this.stop()
    this.id = id
    this.#timer = setTimeout(() => this.stop(), CONFIRM_MS)
  }

  stop() {
    clearTimeout(this.#timer)
    this.id = null
  }
}
