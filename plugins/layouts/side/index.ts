import type { LayoutPlugin, Text } from '../../../ui/layout-plugins/api.ts'
import { direction, faderAlign, faderHeight, look } from '../../../ui/layout-plugins/kit/options.ts'
import { asideOf, fillWith, placeBeside, SIDE } from '../shared/aside.ts'
import { bottomOf } from '../shared/flow.ts'

/** 空著的地方至少這麼高才放說明，換成兩行也放得下。 */
const NOTE_HEIGHT = 42

const NOTES: Record<'left' | 'right' | 'top', Text> = {
  left: {
    en: 'Click an output on the left to expand it here',
    'zh-TW': '點左側的輸出，展開到這裡',
    'zh-CN': '点左侧的输出，展开到这里',
    ja: '左の出力をクリックすると、ここに展開します',
  },
  right: {
    en: 'Click an output on the right to expand it here',
    'zh-TW': '點右側的輸出，展開到這裡',
    'zh-CN': '点右侧的输出，展开到这里',
    ja: '右の出力をクリックすると、ここに展開します',
  },
  top: {
    en: 'Click an output above to expand it here',
    'zh-TW': '點上方的輸出，展開到這裡',
    'zh-CN': '点上方的输出，展开到这里',
    ja: '上の出力をクリックすると、ここに展開します',
  },
}

/** 收合側欄：折疊的群組在側邊排成一欄，展開的填滿其餘的空間，也可以同時留在側欄。全部折疊時仍留在側欄，其餘的空間說明怎麼展開；沒有可以展開的群組時不說明。 */
export const side: LayoutPlugin = {
  api: 1,
  id: 'side',
  name: { en: 'Collapsed aside', 'zh-TW': '收合側欄', 'zh-CN': '收合侧栏', ja: 'たたんでサイドへ' },
  icon: 'M1 1h8v4H1zM1 7h8v4H1zM1 13h8v4H1zM12 1h21v20H12z',
  options: [
    direction('horizontal'),
    SIDE,
    {
      key: 'fillWhenFolded',
      label: {
        en: 'Fill the space when all are collapsed',
        'zh-TW': '全部收合時填滿空間',
        'zh-CN': '全部收合时填满空间',
        ja: 'すべて折りたたんだら全体に広げる',
      },
      type: 'toggle',
      default: false,
    },
    {
      key: 'keepOpen',
      label: {
        en: 'Keep expanded outputs in the sidebar',
        'zh-TW': '展開時保留在側欄',
        'zh-CN': '展开时保留在侧栏',
        ja: '展開してもサイドに残す',
      },
      type: 'toggle',
      default: false,
    },
    ...faderHeight(),
    faderAlign(),
  ],
  edit: { move: 'order' },
  look,
  arrange(input) {
    const { area, groups, options } = input
    const aside = asideOf(input, options.keepOpen === true)
    const allFolded = groups.every(({ folded }) => folded)
    if (aside.length === 0 || (allFolded && options.fillWhenFolded)) {
      const boxes = fillWith(input, groups)
      return { height: bottomOf(boxes), boxes }
    }
    const { boxes, copies, rest, at } = placeBeside(input, aside)
    const height = Math.max(bottomOf(boxes), bottomOf(copies))
    if (Object.keys(copies).length > 0) return { height, boxes, copies }
    const canOpen = aside.some(({ group }) => group.foldable)
    if (aside.length < groups.length || !canOpen || rest.height < NOTE_HEIGHT) return { height, boxes }
    // 說明放在看得到的高度內，側欄比畫面高時也一樣
    return { height: Math.max(height, area.height), boxes, note: { text: NOTES[at], ...rest } }
  },
}
