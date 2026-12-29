import type { ViewLayout } from '../../../ui/layout-plugins/view.ts'
import { LIST_WIDTH } from './outputs.ts'
import Single from './Single.svelte'

/** 單一輸出：一次顯示一個輸出，旁邊或上方可以切換。 */
export const single: ViewLayout = {
  api: 1,
  id: 'single',
  name: { en: 'Single output', 'zh-TW': '單一輸出', 'zh-CN': '单一输出', ja: '出力別' },
  icon: 'M1 1h6v20H1zM10 1h23v20H10z',
  options: [
    {
      key: 'direction',
      type: 'choice',
      default: 'vertical',
      label: { en: 'Direction', 'zh-TW': '方向', 'zh-CN': '方向', ja: '向き' },
      choices: [
        { value: 'vertical', label: { en: 'Vertical', 'zh-TW': '直向', 'zh-CN': '纵向', ja: '縦' } },
        { value: 'horizontal', label: { en: 'Horizontal', 'zh-TW': '橫向', 'zh-CN': '横向', ja: '横' } },
      ],
    },
    {
      key: 'align',
      type: 'choice',
      default: 'center',
      label: { en: 'Fader alignment', 'zh-TW': '推桿對齊', 'zh-CN': '推子对齐', ja: 'フェーダーの配置' },
      choices: [
        { value: 'left', label: { en: 'Left', 'zh-TW': '靠左', 'zh-CN': '靠左', ja: '左寄せ' } },
        { value: 'center', label: { en: 'Center', 'zh-TW': '置中', 'zh-CN': '居中', ja: '中央' } },
        { value: 'right', label: { en: 'Right', 'zh-TW': '靠右', 'zh-CN': '靠右', ja: '右寄せ' } },
      ],
    },
    {
      key: 'outputs',
      type: 'choice',
      default: 'auto',
      label: { en: 'Output list', 'zh-TW': '輸出位置', 'zh-CN': '输出位置', ja: '出力の位置' },
      choices: [
        {
          value: 'auto',
          label: { en: 'Auto', 'zh-TW': '自動', 'zh-CN': '自动', ja: '自動' },
          note: {
            en: 'Shows a list on the left when there is room, and a selector bar on top when there is not.',
            'zh-TW': '視窗夠寬時用左側清單，較窄時改成上方的輸出選擇列。',
            'zh-CN': '窗口够宽时用左侧列表，较窄时改成上方的输出选择栏。',
            ja: '幅が広いときは左の一覧、狭いときは上の選択バーになります。',
          },
        },
        {
          value: 'top',
          label: { en: 'Top', 'zh-TW': '上方', 'zh-CN': '上方', ja: '上' },
          note: {
            en: 'Always uses tabs on top. They scroll when they do not fit.',
            'zh-TW': '固定用上方分頁，放不下時可以捲動。',
            'zh-CN': '固定用上方标签，放不下时可以滚动。',
            ja: '常に上のタブを使います。入りきらないときはスクロールします。',
          },
        },
        {
          value: 'left',
          label: { en: 'Left', 'zh-TW': '左側', 'zh-CN': '左侧', ja: '左' },
          note: {
            en: 'Always uses the left list. Drag its edge to resize.',
            'zh-TW': '固定用左側清單。拖曳邊線可調整寬度。',
            'zh-CN': '固定用左侧列表。拖动边线可调整宽度。',
            ja: '常に左の一覧を使います。境界線をドラッグして幅を変えられます。',
          },
        },
        {
          value: 'right',
          label: { en: 'Right', 'zh-TW': '右側', 'zh-CN': '右侧', ja: '右' },
          note: {
            en: 'Always uses the right list. Drag its edge to resize.',
            'zh-TW': '固定用右側清單。拖曳邊線可調整寬度。',
            'zh-CN': '固定用右侧列表。拖动边线可调整宽度。',
            ja: '常に右の一覧を使います。境界線をドラッグして幅を変えられます。',
          },
        },
      ],
    },
    {
      key: 'listWidth',
      type: 'number',
      min: LIST_WIDTH.icons,
      max: LIST_WIDTH.max,
      step: 1,
      default: LIST_WIDTH.initial,
      label: { en: 'List width', 'zh-TW': '清單寬度', 'zh-CN': '列表宽度', ja: '一覧の幅' },
    },
  ],
  pads: 'own',
  component: Single,
}
