/** 範例排法：每個群組各佔一列。和裝置放在同一個插件裡；說明見 docs/layout-plugins.md。 */
import type { LayoutPlugin } from '../../ui/layout-plugins/api.ts'

const stack: LayoutPlugin = {
  api: 1,
  id: 'stack',
  name: { en: 'Stack', 'zh-TW': '一列一組', 'zh-CN': '一行一组', ja: '縦に並べる' },
  icon: 'M1 1h32v6H1zM1 9h32v6H1zM1 17h32v4H1z',
  options: [
    {
      key: 'wide',
      label: { en: 'Full width', 'zh-TW': '填滿寬度', 'zh-CN': '填满宽度', ja: '幅いっぱい' },
      type: 'toggle',
      default: true,
    },
  ],
  edit: { move: 'order' },
  usesFaderHeight: true,
  arrange({ area, gap, direction, options, groups }) {
    const form = direction === 'vertical' ? 'strips' : 'rows'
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

export default [stack]
