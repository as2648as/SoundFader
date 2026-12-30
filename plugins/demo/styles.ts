/** 範例樣式，寫法見 docs/style-plugins.md。 */
import type { FaderStyle } from '../../ui/style-plugins/api.ts'
import Blocks from './Blocks.svelte'

const blocks: FaderStyle = {
  api: 1,
  id: 'blocks',
  name: { en: 'Blocks', 'zh-TW': '燈格', 'zh-CN': '灯格', ja: 'ブロック' },
  options: [
    {
      id: 'marker',
      name: { en: 'Marker', 'zh-TW': '位置標記', 'zh-CN': '位置标记', ja: '位置の印' },
      type: 'choice',
      default: 'line',
      items: [
        { id: 'line', name: { en: 'Line', 'zh-TW': '橫線', 'zh-CN': '横线', ja: '線' } },
        {
          id: 'dot',
          name: { en: 'Dot', 'zh-TW': '圓點', 'zh-CN': '圆点', ja: '点' },
          note: { en: 'The meter stays fully visible.', 'zh-TW': '不會蓋住音量表。', 'zh-CN': '不会盖住电平表。', ja: 'メーターを隠しません。' },
        },
      ],
    },
    { id: 'zero', name: { en: 'Show 0 dB', 'zh-TW': '標示 0 dB', 'zh-CN': '标示 0 dB', ja: '0 dB を表示' }, type: 'switch', default: true },
  ],
  solo: 'button',
  full: {
    size({ horizontal, place, fixed }) {
      if (!horizontal) return { min: [64, 130 + (fixed ?? 110)], natural: [88, 130 + (fixed ?? 150)] }
      const least = place === 'line' ? 34 : 40
      return { min: [place === 'single' ? 240 : 132, least], natural: [320, Math.max(least, fixed ?? 0)] }
    },
    component: Blocks,
  },
}

export default [blocks]
