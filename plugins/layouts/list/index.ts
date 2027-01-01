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
    {
      id: 'pinned',
      type: 'switch',
      bar: true,
      default: false,
      name: { en: 'Pin outputs', 'zh-TW': '釘選輸出', 'zh-CN': '固定输出', ja: '出力を固定' },
      note: {
        en: 'Choosing an output in the list opens it beside the list instead of replacing the main view.',
        'zh-TW': '點清單時不換掉主畫面，沒有釘選的在旁邊浮出。',
        'zh-CN': '点击列表时不替换主画面，没有固定的在旁边浮出。',
        ja: '一覧で選んでもメイン画面を切り替えず、固定していない出力は横に表示します。',
      },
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
