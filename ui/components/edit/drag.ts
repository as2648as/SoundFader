/** 移動超過這個距離才算拖曳，否則是點擊。 */
const DRAG_START = 5
/** 離邊緣多近時捲動，以及一次捲多少。 */
const EDGE = { size: 28, step: 14 }

/** 沒有移動到算拖曳的距離時，三個都不會呼叫。 */
interface Drag {
  onmove: (event: PointerEvent) => void
  onend: () => void
  /** 按 Esc、被系統中斷或 `signal` 中止，要恢復原狀。 */
  oncancel: () => void
  /** 由外面取消，例如拖曳的東西不見了。 */
  signal?: AbortSignal
}

/**
 * 按下後追蹤指標，直到放開或取消；拖曳或取消之後的那一次放開不算點擊。
 * 監聽整個視窗而不是元素：重排時元素會換位置，元素上的指標追蹤會中斷。
 */
export function trackPointer(start: PointerEvent, { onmove, onend, oncancel, signal }: Drag) {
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
  signal?.addEventListener(
    'abort',
    () => {
      if (isDragging) ignoreRelease()
      finish(oncancel)
    },
    options,
  )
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

/**
 * 放開後瀏覽器會馬上送出點擊，把它攔下來；沒有點擊時由計時器結束。
 * 忙碌時計時器會晚於下一次操作，所以再按下時也要結束，否則那一次點擊會沒有作用。
 */
function ignoreClick() {
  const ignoring = new AbortController()
  const options = { capture: true, signal: ignoring.signal }
  const stop = () => ignoring.abort()
  addEventListener('click', (event) => event.stopPropagation(), options)
  addEventListener('pointerdown', stop, options)
  setTimeout(stop)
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

/** 靠近還能捲動的邊緣時捲動。 */
export function scrollNearEdge(view: Element, { x, y }: { x: number; y: number }) {
  const [isWide, isTall] = [view.scrollWidth > view.clientWidth, view.scrollHeight > view.clientHeight]
  if (!isWide && !isTall) return
  const { overflowX, overflowY } = getComputedStyle(view)
  const { left, right, top, bottom } = view.getBoundingClientRect()
  const step = (at: number, start: number, end: number) => (at > end - EDGE.size ? EDGE.step : at < start + EDGE.size ? -EDGE.step : 0)
  if (isWide && overflowX !== 'hidden' && overflowX !== 'visible') view.scrollLeft += step(x, left, right)
  if (isTall && overflowY !== 'hidden' && overflowY !== 'visible') view.scrollTop += step(y, top, bottom)
}

/** 方向鍵對應的移動方向；直向與橫向的排列都適用。 */
export const arrowStep = ({ key }: KeyboardEvent): -1 | 1 | undefined =>
  ({ ArrowLeft: -1, ArrowUp: -1, ArrowRight: 1, ArrowDown: 1 } as const)[key]
