import { extraRowHeight } from '../layout/overview.ts'
import { showIconsOnly, titleColumnWidth } from '../layout/titles.ts'

/** 編輯版面時，橫向的名稱前面多一個拖曳圓點與間距。 */
const GRIP_WIDTH = 18

const isCut = (text: Element) => text.scrollWidth > text.clientWidth + 1

/** 量出實際大小，決定橫向名稱欄的寬度，以及空間不足時是否只留圖示。 */
export function fitTitles(view: HTMLElement) {
  view.removeAttribute('data-icons-only')
  const rows = [...view.querySelectorAll<HTMLElement>('[data-row]')]

  const fitColumn = () => {
    const titles = rows.map((row) => {
      const icon = row.querySelector('[data-title-icon]')
      const text = row.querySelector('[data-title-text]')
      return { hasIcon: !!icon?.getBoundingClientRect().width, textWidth: text?.scrollWidth ?? 0 }
    })
    if (titles.length > 0) {
      const grip = view.querySelector('[data-grip]') ? GRIP_WIDTH : 0
      view.style.setProperty('--title-column', `${titleColumnWidth(titles, view.dataset.mode === 'single') + grip}px`)
    }
  }

  fitColumn()
  const cut = (parent: Element) => [...parent.querySelectorAll('[data-title-text]')].some(isCut)
  let iconsOnly = false
  for (const group of view.querySelectorAll<HTMLElement>('.group')) {
    group.removeAttribute('data-icons-only')
    const groupRows = [...group.querySelectorAll<HTMLElement>('[data-row]')]
    const groupStrips = [...group.querySelectorAll<HTMLElement>('[data-strip]')]
    const titleIcons = [...group.querySelectorAll<HTMLElement>('[data-title-icon]')]
    const iconKeys = titleIcons.map((icon) => {
      const rendered = icon.firstElementChild
      return rendered?.tagName === 'IMG'
        ? `image:${rendered.getAttribute('src') ?? ''}`
        : `svg:${rendered?.querySelector('path')?.getAttribute('d') ?? ''}`
    })
    const hasDefaultIcon = titleIcons.some((icon) => icon.hasAttribute('data-default-icon'))
    const useIcons =
      (groupRows.length > 0 &&
        showIconsOnly({ layout: 'rows', ...measureRow(groupRows[0]), truncated: groupRows.some(cut) }, iconKeys, hasDefaultIcon)) ||
      (groupStrips.length > 0 &&
        showIconsOnly(
          { layout: 'strips', strips: groupStrips.map((strip) => ({ width: strip.offsetWidth, truncated: cut(strip) })) },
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
  const title = row.querySelector<HTMLElement>('[data-title-text]')?.parentElement
  const fader = row.querySelector<HTMLElement>('[role=slider]')!
  return {
    oneLine: !title || Math.abs(middle(title) - middle(row)) < 4,
    faderWidth: fader.offsetWidth,
    rowWidth: row.offsetWidth,
  }
}

/** 單一輸出：決定名稱欄；橫向時每一列平均分到剩下的空間。 */
export function layOutSingle(view: HTMLElement) {
  fitTitles(view)
  view.style.removeProperty('--row-height')
  view.style.removeProperty('--master-row-height')
  const rows = [...view.querySelectorAll<HTMLElement>('[data-row]')]
  const extra = extraRowHeight(view.clientHeight - (view.firstElementChild as HTMLElement).offsetHeight, rows.length)
  const [row, master] = [false, true].map((isMaster) => rows.find((r) => r.hasAttribute('data-master') === isMaster))
  if (row) view.style.setProperty('--row-height', `${row.offsetHeight + extra}px`)
  if (master) view.style.setProperty('--master-row-height', `${master.offsetHeight + extra}px`)
}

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
