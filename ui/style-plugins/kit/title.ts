import type { StyleOption } from '../api.ts'

/**
 * 推桿標題顯示名稱、圖示，或兩者。主程式依這個選項決定 `channel.titleStyle` 與 `Shape.iconOnly`，
 * 所以代號固定是 `title`；單支推桿另外指定時以它為準。用了 `Title.svelte` 就能放進 `options`。
 */
export const TITLE: StyleOption = {
  id: 'title',
  name: { en: 'Fader title', 'zh-TW': '推桿標題', 'zh-CN': '推子标题', ja: 'フェーダーの見出し' },
  type: 'choice',
  default: 'auto',
  items: [
    {
      id: 'auto',
      name: { en: 'Automatic', 'zh-TW': '自動', 'zh-CN': '自动', ja: '自動' },
      note: {
        en: 'Faders with an icon from a plugin show the icon and text. Others show text only.',
        'zh-TW': '插件提供圖示的推桿同時顯示圖示與文字，其他推桿顯示文字。',
        'zh-CN': '插件提供图标的推子同时显示图标与文字，其他推子显示文字。',
        ja: 'プラグインがアイコンを提供するフェーダーはアイコンと文字、それ以外は文字を表示します。',
      },
    },
    { id: 'text', name: { en: 'Text', 'zh-TW': '文字', 'zh-CN': '文字', ja: '文字' } },
    { id: 'icon', name: { en: 'Icon', 'zh-TW': '圖示', 'zh-CN': '图标', ja: 'アイコン' } },
    { id: 'both', name: { en: 'Both', 'zh-TW': '兩者', 'zh-CN': '两者', ja: '両方' } },
  ],
}
