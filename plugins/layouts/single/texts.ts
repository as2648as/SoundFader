import type { Text } from '../../../ui/layout-plugins/api.ts'

export const TEXTS = {
  allHidden: { en: 'All groups are hidden', 'zh-TW': '所有群組都已隱藏', 'zh-CN': '所有群组都已隐藏', ja: 'すべてのグループが非表示です' },
  editLayout: { en: 'Edit layout', 'zh-TW': '編輯版面', 'zh-CN': '编辑布局', ja: 'レイアウトを編集' },
  resizeList: {
    en: 'Drag to resize, double-click to reset',
    'zh-TW': '拖曳調整清單寬度，雙擊還原',
    'zh-CN': '拖动调整列表宽度，双击还原',
    ja: 'ドラッグで幅を変更、ダブルクリックで戻す',
  },
} satisfies Record<string, Text>
