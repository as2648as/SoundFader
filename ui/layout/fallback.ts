import type { Direction, Form, LayoutPlugin } from '../layout-plugins/api.ts'

/** 還沒排好之前，以及備用排法使用的呈現方式。 */
export const formFor = (direction: Direction): Form => (direction === 'vertical' ? 'strips' : 'rows')

/**
 * 備用的排法：一個接一個放，放不下就換行。
 * 沒有排法插件可以用，或插件算不出正確的結果時使用；編輯時也用它排隱藏的群組。不列在選單。
 */
export const FALLBACK_LAYOUT: LayoutPlugin = {
  api: 1,
  id: 'soundfader.app/fallback',
  name: { en: 'Basic' },
  icon: '',
  edit: { move: 'order' },
  usesFaderHeight: true,
  arrange({ area, gap, direction, groups }) {
    const form = formFor(direction)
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
