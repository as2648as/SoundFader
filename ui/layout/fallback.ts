import type { Direction, LayoutPlugin, Look, OptionValue } from '../layout-plugins/api.ts'
import { direction, faderAlign, faderHeight, faderWidth, look } from '../layout-plugins/kit/options.ts'

/** 讓備用的排法用被代替的排法決定的樣子，畫面才不會突然換方向。 */
export function fallbackOptions({ form, align = 'center', faderHeight, faderWidth }: Look): Record<string, OptionValue> {
  const direction: Direction = form === 'strips' ? 'vertical' : 'horizontal'
  return { direction, faderAlign: align, [`${direction}Height`]: faderHeight ?? 'auto', verticalWidth: faderWidth ?? 'auto' }
}

/**
 * 備用的排法：一個接一個放，放不下就換行。
 * 選的排法找不到、出錯，或顯示不了要跳到的推桿時使用；編輯時也用它排隱藏的群組。不列在選單。
 */
export const FALLBACK_LAYOUT: LayoutPlugin = {
  api: 1,
  id: 'soundfader.app/fallback',
  name: { en: 'Basic' },
  icon: '',
  edit: { move: 'order' },
  options: [direction('horizontal'), faderWidth(), ...faderHeight(), faderAlign()],
  look,
  arrange({ area, gap, options, groups }) {
    const form = look(options).form!
    const boxes: ReturnType<LayoutPlugin['arrange']>['boxes'] = {}
    let [x, y, bottom] = [0, 0, 0]
    for (const { id, forms } of groups) {
      const { natural } = forms[form]!
      const width = Math.min(natural.width, area.width)
      if (x > 0 && x + width > area.width) [x, y] = [0, bottom + gap]
      boxes[id] = { x, y, width, height: natural.height, form }
      x += width + gap
      bottom = Math.max(bottom, y + natural.height)
    }
    return { height: bottom, boxes }
  },
}
