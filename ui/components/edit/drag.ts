interface Drag {
  onmove: (event: PointerEvent) => void
  onend: () => void
  /** 按 Esc 或被系統中斷，要恢復原狀。 */
  oncancel: () => void
}

/**
 * 按下後追蹤指標，直到放開或取消。
 * 監聽整個視窗而不是元素：重排時元素會換位置，元素上的指標追蹤會中斷。
 */
export function trackPointer({ onmove, onend, oncancel }: Drag) {
  const listening = new AbortController()
  const options = { signal: listening.signal }
  const finish = (run: () => void) => () => {
    listening.abort()
    run()
  }
  addEventListener('pointermove', onmove, options)
  addEventListener('pointerup', finish(onend), options)
  addEventListener('pointercancel', finish(oncancel), options)
  // 在其他地方收到之前攔下來，否則會連展開的清單或編輯版面一起離開
  addEventListener(
    'keydown',
    (event) => {
      if (event.key !== 'Escape') return
      event.preventDefault()
      event.stopPropagation()
      finish(oncancel)()
    },
    { ...options, capture: true },
  )
}

/** 方向鍵對應的移動方向；直向與橫向的排列都適用。 */
export const arrowStep = ({ key }: KeyboardEvent): -1 | 1 | undefined =>
  ({ ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 } as const)[key]
