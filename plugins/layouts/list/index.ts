import type { ViewLayout } from '../../../ui/layout-plugins/view.ts'
import { direction, faderAlign, faderHeight, faderWidth, look } from '../../../ui/layout-plugins/kit/options.ts'
import { LIST_WIDTH } from './list-width.ts'
import List from './List.svelte'

/** 清單：旁邊列出輸出，按哪個就看哪個，也可以同時顯示好幾個。 */
export const list: ViewLayout = {
  api: 1,
  id: 'list',
  name: { en: 'List', 'zh-TW': '清單', 'zh-CN': '清单', ja: '一覧' },
  icon: 'M1 1h8v4H1zM1 7h8v4H1zM1 13h8v4H1zM12 1h21v20H12z',
  options: [
    direction('vertical'),
    {
      id: 'side',
      type: 'choice',
      default: 'left',
      name: { en: 'List position', 'zh-TW': '清單放在', 'zh-CN': '清单放在', ja: '一覧の位置' },
      items: [
        { id: 'left', name: { en: 'Left', 'zh-TW': '左側', 'zh-CN': '左侧', ja: '左側' } },
        { id: 'right', name: { en: 'Right', 'zh-TW': '右側', 'zh-CN': '右侧', ja: '右側' } },
      ],
    },
    {
      id: 'listWidth',
      type: 'number',
      hidden: true,
      min: LIST_WIDTH.icons,
      max: LIST_WIDTH.max,
      step: 1,
      default: LIST_WIDTH.initial,
      unit: 'px',
      name: { en: 'List width', 'zh-TW': '清單寬度', 'zh-CN': '清单宽度', ja: '一覧の幅' },
    },
    faderWidth(),
    ...faderHeight(),
    faderAlign(),
  ],
  actions: [
    { key: 'show', label: { en: 'Show as well', 'zh-TW': '同時顯示', 'zh-CN': '同时显示', ja: '同時に表示' }, scope: 'group' },
    { key: 'hide', label: { en: 'Close', 'zh-TW': '收起', 'zh-CN': '收起', ja: '閉じる' }, scope: 'group' },
  ],
  pads: 'own',
  look,
  component: List,
}
