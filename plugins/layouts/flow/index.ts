import type { Choice, LayoutPlugin } from '../../../ui/layout-plugins/api.ts'
import { direction, faderAlign, faderHeight, faderWidth, look } from '../../../ui/layout-plugins/kit/options.ts'
import { ordered } from '../shared/ordered.ts'

const count = (number: number): Choice => ({ id: String(number), name: { en: String(number) } })

/** 依序排列：輸出一個接一個排下去，寬度用滿。 */
export const flow: LayoutPlugin = {
  api: 1,
  id: 'flow',
  name: { en: 'In order', 'zh-TW': '依序排列', 'zh-CN': '依次排列', ja: '順に並べる' },
  icon: 'M1 1h15v9H1zM18 1h15v9H18zM1 12h15v9H1zM18 12h15v9H18z',
  options: [
    direction('horizontal'),
    {
      id: 'columns',
      name: { en: 'Outputs per row', 'zh-TW': '每列幾個', 'zh-CN': '每行几个', ja: '1 行の数' },
      type: 'choice',
      items: [{ id: 'auto', name: { en: 'Automatic', 'zh-TW': '自動', 'zh-CN': '自动', ja: '自動' } }, ...[1, 2, 3, 4].map(count)],
      default: 'auto',
    },
    faderWidth(),
    ...faderHeight(),
    faderAlign(),
  ],
  edit: { move: 'order' },
  look,
  arrange: (input) => ordered(input, input.options.columns === 'auto' ? null : Number(input.options.columns)),
}
