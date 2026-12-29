/** 移動超過這個距離才算拖曳，否則是點擊。 */
const DRAG_START = 5

/** 沒有移動到算拖曳的距離時，三個都不會呼叫。 */
interface Drag {
  onmove: (event: PointerEvent) => void
  onend: () => void
  /** 按 Esc 或被系統中斷，要恢復原狀。 */
  oncancel: () => void
}

/**
 * 按下後追蹤指標，直到放開或取消；拖曳或取消之後的那一次放開不算點擊。
 * 監聽整個視窗而不是元素：重排時元素會換位置，元素上的指標追蹤會中斷。
 */
export function trackPointer(start: PointerEvent, { onmove, onend, oncancel }: Drag) {
  const listening = new AbortController()
  const options = { signal: listening.signal }
  let isDragging = false
  const finish = (run: () => void) => {
    listening.abort()
    if (isDragging) run()
  }
  addEventListener(
    'pointermove',
    (event) => {
      isDragging ||= Math.hypot(event.clientX - start.clientX, event.clientY - start.clientY) >= DRAG_START
      if (isDragging) onmove(event)
    },
    options,
  )
  addEventListener(
    'pointerup',
    () => {
      if (isDragging) ignoreClick()
      finish(onend)
    },
    options,
  )
  addEventListener('pointercancel', () => finish(oncancel), options)
  // 在其他地方收到之前攔下來，否則會連展開的清單或編輯版面一起離開
  addEventListener(
    'keydown',
    (event) => {
      if (event.key !== 'Escape') return
      event.preventDefault()
      event.stopPropagation()
      finish(oncancel)
      ignoreRelease()
    },
    { ...options, capture: true },
  )
}

/** 放開後瀏覽器會馬上送出點擊，把它攔下來。 */
function ignoreClick() {
  const ignoring = new AbortController()
  addEventListener('click', (event) => event.stopPropagation(), { capture: true, signal: ignoring.signal })
  setTimeout(() => ignoring.abort())
}

/** 還按著時，等到放開才攔下點擊；沒有放開就再按下時不再等。 */
function ignoreRelease() {
  const waiting = new AbortController()
  const options = { capture: true, signal: waiting.signal }
  const stop = () => waiting.abort()
  addEventListener(
    'pointerup',
    () => {
      stop()
      ignoreClick()
    },
    options,
  )
  addEventListener('pointercancel', stop, options)
  addEventListener('pointerdown', stop, options)
}

/** 方向鍵對應的移動方向；直向與橫向的排列都適用。 */
export const arrowStep = ({ key }: KeyboardEvent): -1 | 1 | undefined =>
  ({ ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 } as const)[key]
