/** 捲動停下這麼久之後，滾輪才會調整推桿。 */
const PAUSE_MS = 250

/** 可能會捲動的區域；第二種是自己畫的排法用零件標示的。 */
const AREAS = '.scroll, [data-scroll]'

let pannedAt = -Infinity

/** 記下在推桿以外滾動的時間。 */
export function watchPanning(area: HTMLElement) {
  const onwheel = (event: WheelEvent) => {
    if (!(event.target as Element).closest('[role=slider]')) pannedAt = event.timeStamp
  }
  area.addEventListener('wheel', onwheel, { passive: true })
  return () => area.removeEventListener('wheel', onwheel)
}

/** 正在捲動畫面，只是途中經過這支推桿：這次滾動要留給畫面。 */
export function isPanning(event: WheelEvent & { currentTarget: HTMLElement }): boolean {
  // 瀏覽器先捲動才通知，這時推桿可能剛好移到滑鼠下；事件不能取消，代表畫面已經捲動了
  const isLate = !event.cancelable
  if ((!isLate && event.timeStamp - pannedAt >= PAUSE_MS) || !canScroll(event.currentTarget)) return false
  pannedAt = event.timeStamp
  return true
}

function canScroll(element: HTMLElement): boolean {
  for (let area = element.closest(AREAS); area; area = area.parentElement!.closest(AREAS)) {
    if (area.scrollHeight > area.clientHeight + 1) return true
  }
  return false
}
