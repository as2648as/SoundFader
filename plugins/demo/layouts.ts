/** 範例排法，和裝置放在同一個插件裡；說明見 docs/layout-plugins.md。 */
import type { Change, Group, LayoutPlugin, Section } from '../../ui/layout-plugins/api.ts'
import { direction, faderHeight, look } from '../../ui/layout-plugins/kit/options.ts'

/** 每個群組各佔一列。 */
const stack: LayoutPlugin = {
  api: 1,
  id: 'stack',
  name: { en: 'Stack', 'zh-TW': '一列一組', 'zh-CN': '一行一组', ja: '縦に並べる' },
  icon: 'M1 1h32v6H1zM1 9h32v6H1zM1 17h32v4H1z',
  options: [
    direction('horizontal'),
    ...faderHeight(),
    {
      key: 'wide',
      label: { en: 'Full width', 'zh-TW': '填滿寬度', 'zh-CN': '填满宽度', ja: '幅いっぱい' },
      type: 'toggle',
      default: true,
    },
  ],
  edit: { move: 'order' },
  look,
  arrange({ area, gap, options, groups }) {
    const form = options.direction === 'vertical' ? 'strips' : 'rows'
    const boxes: ReturnType<LayoutPlugin['arrange']>['boxes'] = {}
    let y = 0
    for (const { id, forms } of groups) {
      const { natural } = forms[form]!
      const width = options.wide ? area.width : Math.min(area.width, natural.width)
      boxes[id] = { x: 0, y, width, height: natural.height, form }
      y += natural.height + gap
    }
    return { height: Math.max(0, y - gap), boxes }
  },
}

/** 區塊的標題佔用的高度，由主程式固定。 */
const TITLE = 28
/** 比這個窄時，區塊左右不留空隙，群組才放得下。 */
const NARROW = 400

/** 存的內容可能來自別的版本，或被改過。 */
function isFavorite({ data }: Pick<Group, 'data'>): boolean {
  const saved = data as { version?: unknown; favorite?: unknown } | null
  return saved?.version === 1 && saved.favorite === true
}

/** 常用的群組放在上面一區。用到挑選推桿、自行處理折疊、自己的動作與分區。 */
const favorites: LayoutPlugin = {
  api: 1,
  id: 'favorites',
  name: { en: 'Favorites first', 'zh-TW': '常用在上', 'zh-CN': '常用在上', ja: 'お気に入りを上に' },
  icon: 'M1 1h32v9H1zM1 13h15v8H1zM18 13h15v8H18z',
  options: [
    direction('horizontal'),
    ...faderHeight(),
    {
      key: 'idle',
      label: {
        en: 'Show programs that are not running',
        'zh-TW': '顯示沒有執行的程式',
        'zh-CN': '显示没有运行的程序',
        ja: '起動していないアプリも表示',
      },
      type: 'toggle',
      default: false,
    },
  ],
  edit: { move: 'order', toggle: true },
  actions: [
    {
      key: 'favorite',
      label: { en: 'Add to or remove from favorites', 'zh-TW': '加入或移出常用', 'zh-CN': '加入或移出常用', ja: 'お気に入りに追加・解除' },
      scope: 'group',
    },
    { key: 'clear', label: { en: 'Clear favorites', 'zh-TW': '清空常用', 'zh-CN': '清空常用', ja: 'お気に入りをすべて解除' }, scope: 'overview' },
  ],
  look,

  /** 展開時不列沒有執行的程式；折疊後除了總輸出，也留下正在獨奏的。 */
  select({ groups, options }) {
    const picked: Record<string, string[]> = {}
    for (const { id, folded, faders } of groups) {
      const shown = faders.filter(({ master, soloed, idle }) => master || (folded ? soloed : options.idle || !idle))
      // 至少要有一支；沒有時不列，由主程式用預設的
      if (shown.length > 0) picked[id] = shown.map((fader) => fader.id)
    }
    return picked
  },

  arrange({ area, gap, options, groups }) {
    const form = options.direction === 'vertical' ? 'strips' : 'rows'
    const boxes: ReturnType<LayoutPlugin['arrange']>['boxes'] = {}
    const sections: Section[] = []
    let y = 0

    /** 由左到右排，放不下就換行；傳回最下面的位置。 */
    const flow = (members: Group[], left: number, width: number, top: number) => {
      let [x, bottom] = [left, top]
      for (const { id, forms } of members) {
        const { natural } = forms[form]!
        const wide = Math.min(natural.width, width)
        if (x > left && x + wide > left + width) [x, top] = [left, bottom + gap]
        boxes[id] = { x, y: top, width: wide, height: natural.height, form }
        x += wide + gap
        bottom = Math.max(bottom, top + natural.height)
      }
      return bottom
    }

    const parts = [
      { id: 'favorites', title: { en: 'Favorites', 'zh-TW': '常用', 'zh-CN': '常用', ja: 'お気に入り' }, members: groups.filter(isFavorite) },
      { id: 'others', title: { en: 'Others', 'zh-TW': '其他', 'zh-CN': '其他', ja: 'その他' }, members: groups.filter((group) => !isFavorite(group)) },
    ].filter(({ members }) => members.length > 0)
    // 沒有常用的就不必分區
    if (parts[0]?.id !== 'favorites') return { height: flow(groups, 0, area.width, 0), boxes }
    for (const { id, title, members } of parts) {
      const pad = area.width < NARROW ? 0 : gap
      const height = flow(members, pad, area.width - 2 * pad, y + TITLE) + gap - y
      sections.push({ id, title, x: 0, y, width: area.width, height })
      y += height + gap
    }
    return { height: y - gap, boxes, sections }
  },

  change({ groups }, action): Change {
    if (action.kind === 'toggle') {
      const opens = groups.find(({ id }) => id === action.id)!.folded
      // 一次只展開一組
      const closing = groups.filter(({ id, folded }) => opens && !folded && id !== action.id)
      return { folded: { ...Object.fromEntries(closing.map(({ id }) => [id, true])), [action.id]: !opens } }
    }
    if (action.kind !== 'action') return {}
    if (action.key === 'clear') return { data: Object.fromEntries(groups.filter(isFavorite).map(({ id }) => [id, null])) }
    const group = groups.find(({ id }) => id === action.id)!
    return { data: { [group.id]: isFavorite(group) ? null : { version: 1, favorite: true } } }
  },
}

export default [stack, favorites]
