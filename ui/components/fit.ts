/**
 * 放不下時先收起標了 `data-optional` 的項目：數字大的先收，相同時從最後面開始。
 * 狀態列與群組標題共用；收起的不佔位置，鍵盤也不會走到。
 */
export const optionalIn = (element: HTMLElement) =>
  [...element.querySelectorAll<HTMLElement>('[data-optional]')]
    .map((item, index) => ({ item, index, order: Number(item.dataset.optional) }))
    .sort((a, b) => b.order - a.order || b.index - a.index)
    .map(({ item }) => item)

/** 上一層用 `data-trimmed` 知道裡面有東西收起來，例如標籤只剩圖示。 */
export function setFolded(item: HTMLElement, folded: boolean) {
  if (item.hidden === folded) return
  item.hidden = folded
  item.toggleAttribute('data-folded', folded)
  item.parentElement!.toggleAttribute('data-trimmed', folded)
}

/** 一個標題要收起的項目，以及依序收起 0、1、2… 個時需要的寬度。 */
interface Needs {
  items: HTMLElement[]
  widths: number[]
}

const known = new WeakMap<Element, Needs>()

/** 每一輪先全部量完再一起收，群組很多時才不會反覆重新排版。 */
function measure(titles: readonly HTMLElement[]) {
  const all = titles.map((title) => ({ title, items: optionalIn(title), widths: [] as number[] }))
  for (const { title, items } of all) {
    for (const item of items) setFolded(item, false)
    title.style.width = 'max-content'
  }
  for (let left = all; left.length > 0; ) {
    for (const one of left) one.widths.push(one.title.getBoundingClientRect().width)
    left = left.filter(({ items, widths }) => widths.length <= items.length)
    for (const { items, widths } of left) setFolded(items[widths.length - 1], true)
  }
  for (const { title, items, widths } of all) {
    title.style.width = ''
    known.set(title, { items, widths })
  }
}

/** 小數計算的誤差。 */
const TOLERANCE = 0.5

function fitTitles(entries: readonly ResizeObserverEntry[]) {
  const unknown = entries.map(({ target }) => target as HTMLElement).filter((title) => !known.has(title))
  if (unknown.length > 0) measure(unknown)
  for (const { target, contentRect } of entries) {
    const { items, widths } = known.get(target)!
    const enough = widths.findIndex((width) => width <= contentRect.width + TOLERANCE)
    const count = enough < 0 ? items.length : enough
    items.forEach((item, index) => setFolded(item, index < count))
  }
}

let sizes: ResizeObserver | undefined

/** 大小改變時決定群組標題要收起什麼；同一個畫面更新裡的全部標題一起處理。內容改變時重新呼叫。 */
export function watchTitle(title: HTMLElement) {
  sizes ??= new ResizeObserver(fitTitles)
  const observer = sizes
  known.delete(title)
  observer.observe(title)
  return () => observer.unobserve(title)
}
