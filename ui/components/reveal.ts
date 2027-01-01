/** 捲到畫面上的推桿、輸出或按鈕，並閃動讓使用者找到它。 */
import type { Jump } from '../state/api.ts'

const MARKS: Partial<Record<Jump['type'], string>> = { fader: 'data-channel', group: 'data-group', pad: 'data-pad' }
const FLASH_MS = 1400
/** 正在閃動的元素；再閃一次時從頭播，不會疊加變亮。 */
const flashing = new WeakMap<HTMLElement, Animation>()

/** 主畫面上找不到時回傳 false。 */
export function reveal({ type, id }: Jump, position: 'nearest' | 'center'): boolean {
  const mark = MARKS[type]
  const element = mark && document.querySelector<HTMLElement>(`[data-region] [${mark}="${CSS.escape(id)}"]`)
  if (!element || !element.checkVisibility()) return false
  // 群組還在移到新位置的途中時，量到的是原本的位置
  for (const animation of element.closest('.card')?.getAnimations() ?? []) animation.finish()
  // 底部面板打開時，主畫面可能比推桿矮，這時先露出名稱
  const isTall = element.offsetHeight > (element.closest('main, [data-region]')?.clientHeight ?? Infinity)
  element.scrollIntoView({ block: position === 'center' && isTall ? 'start' : position, inline: position })
  flash(element)
  return true
}

/** 外框停一下再慢慢淡出。系統關閉動畫時不淡出，時間到就消失。 */
function flash(element: HTMLElement) {
  flashing.get(element)?.cancel()
  const live = (percent: number) => `color-mix(in srgb, var(--live) ${percent}%, transparent)`
  // 用 outline 才不會被推桿自己的底色蓋住，也不影響排版
  const look = (line: number, fill: number): Keyframe => ({
    outline: `2px solid ${live(line)}`,
    outlineOffset: '-2px',
    boxShadow: `inset 0 0 0 100vmax ${live(fill)}`,
  })
  const shown = look(90, 8)
  const isStill = matchMedia('(prefers-reduced-motion: reduce)').matches
  const frames = isStill ? [shown, shown] : [shown, { ...shown, offset: 0.25 }, look(0, 0)]
  flashing.set(element, element.animate(frames, { duration: FLASH_MS, easing: isStill ? 'linear' : 'ease-out' }))
}
