/**
 * 工具列放不下時，先收起標了 `data-optional` 的按鈕：數字大的先收，相同時從最後面開始。
 * 收起的不佔位置，鍵盤也不會走到。
 */
export function fitTools(bar: HTMLElement) {
  /** 上次收起的；換排法後可能變成一定要顯示的，所以每次都先全部恢復。 */
  let folded: HTMLElement[] = []
  const fit = () => {
    for (const element of folded) element.hidden = false
    folded = []
    const optional = [...bar.querySelectorAll<HTMLElement>('[data-optional]')]
      .map((element, index) => ({ element, index, order: Number(element.dataset.optional) }))
      .sort((a, b) => b.order - a.order || b.index - a.index)
    for (const { element } of optional) {
      if (bar.scrollWidth <= bar.clientWidth) break
      element.hidden = true
      folded.push(element)
    }
  }
  const sizes = new ResizeObserver(fit)
  sizes.observe(bar)
  // 只看內容有沒有改變，自己收起來時不會再觸發
  const contents = new MutationObserver(fit)
  contents.observe(bar, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['data-optional', 'class'] })
  fit()
  return () => {
    sizes.disconnect()
    contents.disconnect()
  }
}
