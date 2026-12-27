/** 滾輪要能阻止畫面捲動，所以不能用 Svelte 預設的 passive 監聽。 */
export const onWheel = (run: (delta: number, event: WheelEvent) => void) => (element: HTMLElement) => {
  const onwheel = (event: WheelEvent) => {
    event.preventDefault()
    const delta = event.deltaY || event.deltaX
    if (delta !== 0) run(delta, event)
  }
  element.addEventListener('wheel', onwheel, { passive: false })
  return () => element.removeEventListener('wheel', onwheel)
}
