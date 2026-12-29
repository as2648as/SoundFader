/**
 * 狀態列放不下時，先收起標了 `data-optional` 的項目：數字大的先收，相同時從最後面開始。
 * 收起的不佔位置，鍵盤也不會走到；收起的小工具 (`data-widget`) 由 `data-more` 的按鈕打開，並用 `ontuck` 告知。
 */
export function fitTools(bar: HTMLElement, ontuck: (widgets: string[]) => void) {
  const slots = () => [...bar.querySelectorAll<HTMLElement>('[data-widget]')]
  /** 每個小工具沒有收起時的寬度。 */
  const widths = new Map<Element, number>()
  let tucked = ''

  /** 可以捲動的部分壓縮後不會撐開整列，要另外看。 */
  const isCramped = () =>
    [bar, ...bar.querySelectorAll('[data-shrinks]')].some(({ scrollWidth, clientWidth }) => scrollWidth > clientWidth)

  function fit() {
    const more = bar.querySelector<HTMLElement>('[data-more]')
    const optional = [...bar.querySelectorAll<HTMLElement>('[data-optional]')]
      .map((element, index) => ({ element, index, order: Number(element.dataset.optional) }))
      .sort((a, b) => b.order - a.order || b.index - a.index)
    // 換排法後可能變成一定要顯示的，所以每次都先把上次收起的全部恢復
    for (const element of bar.querySelectorAll<HTMLElement>('[data-folded]')) {
      element.hidden = false
      delete element.dataset.folded
    }
    // 先不佔位置；直接隱藏會失去焦點
    if (more) more.style.position = 'absolute'
    for (const slot of slots()) widths.set(slot, slot.offsetWidth)
    for (const { element } of optional) {
      if (!isCramped()) break
      element.hidden = true
      element.dataset.folded = ''
      if (more && element.matches('[data-widget]')) {
        more.hidden = false
        more.style.position = ''
      }
    }
    const now = slots().filter(({ hidden }) => hidden).map(({ dataset }) => dataset.widget!)
    if (more) more.hidden = now.length === 0
    if (now.join() !== tucked) ontuck(now)
    tucked = now.join()
  }

  let frame = 0
  // 小工具的文字每次改變都重排太浪費，寬度真的變了才需要
  const sizes = new ResizeObserver((entries) => {
    if (entries.some(({ target }) => target === bar)) fit()
    else if (entries.some(({ target }) => !(target as HTMLElement).hidden && (target as HTMLElement).offsetWidth !== widths.get(target))) {
      cancelAnimationFrame(frame)
      frame = requestAnimationFrame(fit)
    }
  })
  const observe = () => {
    sizes.disconnect()
    for (const one of [bar, ...slots()]) sizes.observe(one)
  }
  // 只看內容有沒有改變，自己收起來時不會再觸發
  const contents = new MutationObserver((changes) => {
    if (changes.every(({ target }) => (target instanceof Element ? target : target.parentElement)?.closest('[data-widget], [data-popup]'))) return
    observe()
    fit()
  })
  contents.observe(bar, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['data-optional', 'class'] })
  observe()
  fit()
  return () => {
    cancelAnimationFrame(frame)
    sizes.disconnect()
    contents.disconnect()
  }
}
