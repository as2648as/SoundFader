/** 樣式第一次出現後，檢查必要的元素有沒有放上、看不看得到、夠不夠大。 */
import type { Place } from '../../style-plugins/api.ts'
import type { ControlName } from './controls.ts'

/** 按鈕與操作區的寬高都不能小於這個值 (px)。 */
const LEAST = 20
/** 橫向的一列不超過這個寬度時放不下全部，可以先收起數值與獨奏。 */
const NARROW_ROW = 220

export interface Placed {
  horizontal: boolean
  place: Place
  hasMute: boolean
  hasSolo: boolean
  /** 主程式給的寬度。 */
  width: number
}

const NAMES: Record<ControlName, string> = {
  title: '名稱 (controls.title)',
  level: '數值 (controls.level)',
  fader: '操作區 (controls.fader)',
  mute: '靜音 (controls.mute)',
  solo: '獨奏 (controls.solo)',
}

/** 這種情況下一定要看得到的。 */
function required({ horizontal, place, hasMute, hasSolo, width }: Placed): ControlName[] {
  if (place === 'compact') return ['fader']
  const isNarrow = horizontal && width <= NARROW_ROW
  const isTitled = !horizontal || place === 'single' || place === 'group'
  const names: [ControlName, boolean][] = [
    ['title', isTitled],
    ['level', !isNarrow],
    ['fader', true],
    ['mute', hasMute],
    ['solo', hasSolo && !isNarrow],
  ]
  return names.filter(([, isRequired]) => isRequired).map(([name]) => name)
}

/** 樣式自己有沒有把元素藏起來；主程式淡入群組等造成的透明不算。 */
function isHidden(element: HTMLElement, body: HTMLElement): boolean {
  const { width, height } = element.getBoundingClientRect()
  if (width === 0 || height === 0) return true
  if (getComputedStyle(element).visibility !== getComputedStyle(body).visibility) return true
  for (let one: HTMLElement | null = element; one && one !== body; one = one.parentElement) {
    if (getComputedStyle(one).opacity === '0') return true
  }
  return false
}

/** 哪裡不合格；null 是可以使用。`body` 是樣式所在的元素。 */
export function problemOf(controls: ReadonlyMap<ControlName, HTMLElement>, body: HTMLElement, placed: Placed): string | null {
  for (const name of required(placed)) {
    const element = controls.get(name)
    if (!element) return `沒有放上${NAMES[name]}`
    if (isHidden(element, body)) return `看不見${NAMES[name]}`
    const { width, height } = element.getBoundingClientRect()
    const isText = name === 'title' || name === 'level'
    // 縮放時會有小數誤差
    if (!isText && (width < LEAST - 0.5 || height < LEAST - 0.5)) {
      return `${NAMES[name]}只有 ${Math.round(width)} x ${Math.round(height)}，至少要 ${LEAST} x ${LEAST}`
    }
  }
  return null
}
