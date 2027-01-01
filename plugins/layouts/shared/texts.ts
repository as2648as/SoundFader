import type { Text } from '../../../ui/layout-plugins/api.ts'

export const TEXTS = {
  allHidden: { en: 'All outputs are hidden', 'zh-TW': '所有輸出都已隱藏', 'zh-CN': '所有输出都已隐藏', ja: 'すべての出力が非表示です' },
  editLayout: { en: 'Edit layout', 'zh-TW': '編輯版面', 'zh-CN': '编辑布局', ja: 'レイアウトを編集' },
  chooseOutput: { en: 'Choose output', 'zh-TW': '選擇輸出', 'zh-CN': '选择输出', ja: '出力を選択' },
  muted: { en: 'Muted', 'zh-TW': '靜音中', 'zh-CN': '静音中', ja: 'ミュート中' },
  show: { en: 'Show {name} as well', 'zh-TW': '同時顯示「{name}」', 'zh-CN': '同时显示“{name}”', ja: '「{name}」も表示' },
  hide: { en: 'Close {name}', 'zh-TW': '收起「{name}」', 'zh-CN': '收起“{name}”', ja: '「{name}」を閉じる' },
  fold: { en: 'Collapse', 'zh-TW': '收合', 'zh-CN': '收合', ja: '折りたたむ' },
  unfold: { en: 'Expand', 'zh-TW': '展開', 'zh-CN': '展开', ja: '展開' },
  foldedCount: { en: '{count} hidden', 'zh-TW': '收起 {count} 個', 'zh-CN': '收起 {count} 个', ja: '{count} 個を非表示' },
  nothingPlaying: { en: 'Nothing is playing', 'zh-TW': '沒有程式在播放', 'zh-CN': '没有程序在播放', ja: '再生中のアプリはありません' },
  overload: { en: 'Overload', 'zh-TW': '過載', 'zh-CN': '过载', ja: 'レベルオーバー' },
  resizeList: {
    en: 'Drag to resize, double-click to reset',
    'zh-TW': '拖曳調整清單寬度，雙擊還原',
    'zh-CN': '拖动调整列表宽度，双击还原',
    ja: 'ドラッグで幅を変更、ダブルクリックで戻す',
  },
} satisfies Record<string, Text>

/** 目前語言的文字；`{name}` 換成 `values` 的內容。 */
export const say = (text: Text, language: keyof Text, values: Record<string, string | number> = {}) =>
  (text[language] ?? text.en).replace(/\{(\w+)\}/g, (_, name: string) => String(values[name]))
