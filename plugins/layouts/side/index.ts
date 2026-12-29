import type { LayoutPlugin } from '../../../ui/layout-plugins/api.ts'
import { direction, faderAlign, faderHeight, look } from '../../../ui/layout-plugins/kit/options.ts'
import { asideOf, fillWith, placeBeside, SIDE } from '../shared/aside.ts'
import { bottomOf, tallest } from '../shared/flow.ts'

/** 收合側欄：折疊的群組在側邊排成一欄，展開的填滿其餘的空間。全部折疊時改成填滿整個空間。 */
export const side: LayoutPlugin = {
  api: 1,
  id: 'side',
  name: { en: 'Collapsed aside', 'zh-TW': '收合側欄', 'zh-CN': '收合侧栏', ja: 'たたんでサイドへ' },
  icon: 'M1 1h8v4H1zM1 7h8v4H1zM1 13h8v4H1zM12 1h21v20H12z',
  options: [direction('horizontal'), SIDE, ...faderHeight(), faderAlign()],
  edit: { move: 'order' },
  look,
  arrange(input) {
    const aside = asideOf(input)
    const allFolded = input.groups.every(({ folded }) => folded)
    const boxes =
      aside.length === 0 || allFolded ? fillWith(input, input.groups) : placeBeside(input, aside, (_, all) => tallest(all)).boxes
    return { height: bottomOf(boxes), boxes }
  },
}
