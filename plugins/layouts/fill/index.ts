import type { LayoutPlugin } from '../../../ui/layout-plugins/api.ts'
import { direction, directionOf, faderAlign, faderHeight, heightOf, look } from '../../../ui/layout-plugins/kit/options.ts'
import { bottomOf } from '../shared/flow.ts'
import { stretch } from '../shared/stretch.ts'

/** 填滿空間：依內容排好後，放大到填滿看得到的區域。 */
export const fill: LayoutPlugin = {
  api: 1,
  id: 'fill',
  name: { en: 'Fill space', 'zh-TW': '填滿空間', 'zh-CN': '填满空间', ja: '全体に広げる' },
  icon: 'M1 1h15v20H1zM18 1h7v20h-7zM27 1h6v20h-6z',
  options: [direction('horizontal'), ...faderHeight(), faderAlign()],
  edit: { move: 'order' },
  look,
  arrange({ area, gap, options, groups }) {
    const boxes = stretch(groups, directionOf(options), { ...area, x: 0, y: 0, gap, fixedHeight: heightOf(options) !== null })
    return { height: bottomOf(boxes), boxes }
  },
}
