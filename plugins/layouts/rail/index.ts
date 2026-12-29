import type { LayoutPlugin, Text } from '../../../ui/layout-plugins/api.ts'
import { direction, faderAlign, faderHeight, look } from '../../../ui/layout-plugins/kit/options.ts'
import { asideOf, fillWith, placeBeside, SIDE } from '../shared/aside.ts'
import { bottomOf, naturalHeight } from '../shared/flow.ts'

/** 空著的地方至少這麼高才放說明，換成兩行也放得下。 */
const NOTE_HEIGHT = 42

const NOTES: Record<'left' | 'right' | 'top', Text> = {
  left: {
    en: 'Click a group on the left to expand it here',
    'zh-TW': '點左側的群組，展開到這裡',
    'zh-CN': '点左侧的群组，展开到这里',
    ja: '左のグループをクリックすると、ここに展開します',
  },
  right: {
    en: 'Click a group on the right to expand it here',
    'zh-TW': '點右側的群組，展開到這裡',
    'zh-CN': '点右侧的群组，展开到这里',
    ja: '右のグループをクリックすると、ここに展開します',
  },
  top: {
    en: 'Click a group above to expand it here',
    'zh-TW': '點上方的群組，展開到這裡',
    'zh-CN': '点上方的群组，展开到这里',
    ja: '上のグループをクリックすると、ここに展開します',
  },
}

/** 固定側欄：和收合側欄相同，但全部折疊時仍留在側欄，其餘的空間說明怎麼展開。 */
export const rail: LayoutPlugin = {
  api: 1,
  id: 'rail',
  name: { en: 'Fixed sidebar', 'zh-TW': '固定側欄', 'zh-CN': '固定侧栏', ja: '固定サイドバー' },
  icon: 'M1 1h9v20H1zM13 1h20v9H13zM13 12h20v9H13z',
  options: [direction('horizontal'), SIDE, ...faderHeight(), faderAlign()],
  edit: { move: 'order' },
  look,
  arrange(input) {
    const { area, groups } = input
    const aside = asideOf(input)
    if (aside.length === 0) {
      const boxes = fillWith(input, groups)
      return { height: bottomOf(boxes), boxes }
    }
    // 各用自己的高度，展開最高的那一組時，其他的才不會跟著變矮
    const { boxes, rest, at } = placeBeside(input, aside, naturalHeight)
    const height = bottomOf(boxes)
    if (aside.length < groups.length || rest.height < NOTE_HEIGHT) return { height, boxes }
    // 說明放在看得到的高度內，側欄比畫面高時也一樣
    return { height: Math.max(height, area.height), boxes, note: { text: NOTES[at], ...rest } }
  },
}
