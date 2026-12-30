import { extraRowHeight } from '../layout/overview.ts'
import { showIconsOnly, titleColumnWidth } from '../layout/titles.ts'

/** 一支推桿的名稱；樣式沒有用共用的 Title 時，以放上操作的元素代替。 */
const textIn = (channel: Element) => channel.querySelector('[data-title-text], [data-title]:not(:has([data-title-text], [data-title-icon]))')

const isCut = (channel: Element) => {
  const text = textIn(channel)
  return text !== null && text.scrollWidth > text.clientWidth + 1
}

/** 量出實際大小，決定橫向名稱欄的寬度，以及空間不足時是否只留圖示。`roomy` 是空間較大，名稱欄可以比較寬。 */
export function fitTitles(view: HTMLElement, roomy = false) {
  view.removeAttribute('data-icons-only')
  const rows = [...view.querySelectorAll<HTMLElement>('[data-row]')]

  const fitColumn = () => {
    const titles = rows.map((row) => {
      const icon = row.querySelector('[data-title-icon]')
      return { hasIcon: !!icon?.getBoundingClientRect().width, textWidth: textIn(row)?.scrollWidth ?? 0 }
    })
    if (titles.length > 0) {
      view.style.setProperty('--title-column', `${titleColumnWidth(titles, roomy)}px`)
    }
  }

  fitColumn()
  let iconsOnly = false
  for (const group of view.querySelectorAll<HTMLElement>('.group')) {
    group.removeAttribute('data-icons-only')
    const groupRows = [...group.querySelectorAll<HTMLElement>('[data-row]')]
    const groupStrips = [...group.querySelectorAll<HTMLElement>('[data-strip]')]
    const titled = [...groupRows, ...groupStrips]
    const iconKeys = titled.map((channel) => channel.dataset.icon!)
    const hasDefaultIcon = titled.some((channel) => channel.hasAttribute('data-default-icon'))
    const truncated = groupRows.some(isCut)
    const useIcons =
      // 樣式不同時，每一列剩下的空間也不同
      groupRows.some((row) => showIconsOnly({ layout: 'rows', ...measureRow(row), truncated }, iconKeys, hasDefaultIcon)) ||
      (groupStrips.length > 0 &&
        showIconsOnly(
          { layout: 'strips', strips: groupStrips.map((strip) => ({ width: strip.offsetWidth, truncated: isCut(strip) })) },
          iconKeys,
          hasDefaultIcon,
        ))
    if (useIcons) {
      group.setAttribute('data-icons-only', '')
      iconsOnly = true
    }
  }
  if (iconsOnly) fitColumn()
}

function measureRow(row: HTMLElement) {
  const middle = (element: HTMLElement) => element.getBoundingClientRect().top + element.offsetHeight / 2
  const title = row.querySelector<HTMLElement>('[data-title]')
  // 外部的樣式第一次使用前要先準備，這時還沒有內容
  const fader = row.querySelector<HTMLElement>('[role=slider]')
  return {
    oneLine: !title || Math.abs(middle(title) - middle(row)) < 4,
    faderWidth: !fader || getComputedStyle(fader).getPropertyValue('--drag-length') ? Infinity : fader.offsetWidth,
    rowWidth: row.offsetWidth,
  }
}

/** 一個輸出：決定名稱欄；橫向時每一列平均分到剩下的空間。 */
export function layOutGroup(view: HTMLElement, roomy: boolean) {
  fitTitles(view, roomy)
  const rows = [...view.querySelectorAll<HTMLElement>('[data-row]')]
  for (const row of rows) row.style.removeProperty('--row-height')
  const extra = extraRowHeight(view.clientHeight - (view.firstElementChild as HTMLElement).offsetHeight, rows.length)
  // 樣式不同時每一列的高度也不同，先全部量完再改
  const heights = rows.map((row) => row.offsetHeight + extra)
  rows.forEach((row, index) => row.style.setProperty('--row-height', `${heights[index]}px`))
}

/** 直向的推桿與群組標題靠哪一邊；標題依兩側要不要分到剩下的空間決定。 */
export const alignVariables = (align: 'left' | 'center' | 'right') => ({
  '--align': { left: 'flex-start', center: 'center', right: 'flex-end' }[align],
  '--before': align === 'left' ? '0' : '1',
  '--after': align === 'right' ? '0' : '1',
})

/** 目前畫面上推桿的高度：直向是推桿本身，橫向是整列。 */
export function measureHeight(root: HTMLElement): number {
  const element =
    root.querySelector('[data-row]:not([data-master])') ??
    root.querySelector('[data-strip]:not([data-folded] *) [role=slider]') ??
    root.querySelector('[data-strip] [role=slider]')
  return element?.getBoundingClientRect().height ?? 0
}

/** 閃動三下，讓使用者找到跳轉的位置。 */
export function flash(element: HTMLElement) {
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return
  const colors = ['transparent', 'color-mix(in srgb, var(--live) 45%, transparent)', 'transparent']
  element.animate(
    colors.map((color) => ({ boxShadow: `inset 0 0 0 100vmax ${color}` })),
    { duration: 420, iterations: 3, easing: 'ease-in-out' },
  )
}

/** 還有內容的那一側淡出。 */
export function fadeEdges(view: HTMLElement) {
  view.toggleAttribute('data-more-above', view.scrollTop > 1)
  view.toggleAttribute('data-more-below', view.scrollTop + view.clientHeight < view.scrollHeight - 1)
}

/** 左右還有分頁的那一側淡出。 */
export function fadeSides(tabs: HTMLElement) {
  tabs.toggleAttribute('data-more-left', tabs.scrollLeft > 1)
  tabs.toggleAttribute('data-more-right', tabs.scrollLeft + tabs.clientWidth < tabs.scrollWidth - 1)
}

/** 選到的輸出換了、清單剛打開或大小改變時，把它捲進看得見的位置。 */
export function keepSelectedVisible(list: HTMLElement, selected: string) {
  const observer = new ResizeObserver(() =>
    list.querySelector(`[data-output="${CSS.escape(selected)}"]`)?.scrollIntoView({ block: 'nearest', inline: 'nearest' }),
  )
  observer.observe(list)
  return () => observer.disconnect()
}

/** 捲動時讓捲軸變亮，停下後淡回去。 */
export function highlightScrollbars(root: HTMLElement) {
  const timers = new Map<HTMLElement, number>()
  const onscroll = (event: Event) => {
    const element = event.target as HTMLElement
    element.setAttribute('data-scrolling', '')
    clearTimeout(timers.get(element))
    timers.set(
      element,
      window.setTimeout(() => {
        element.removeAttribute('data-scrolling')
        timers.delete(element)
      }, 900),
    )
  }
  root.addEventListener('scroll', onscroll, true)
  return () => {
    root.removeEventListener('scroll', onscroll, true)
    timers.forEach((timer) => clearTimeout(timer))
  }
}
