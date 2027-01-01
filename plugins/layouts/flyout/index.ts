import type { ViewLayout } from '../../../ui/layout-plugins/view.ts'
import Flyout from './Flyout.svelte'

/** 小面板：主要輸出與正在播放的程式，由上往下排。預設放在系統匣的小面板，主畫面也能用。 */
export const flyout: ViewLayout = {
  api: 1,
  id: 'flyout',
  name: { en: 'Now playing', 'zh-TW': '正在播放', 'zh-CN': '正在播放', ja: '再生中' },
  icon: 'M1 1h32v5H1zM1 8h9v3H1zM12 8h21v3H12zM1 13h9v3H1zM12 13h21v3H12zM1 18h9v3H1zM12 18h21v3H12z',
  height: 'content',
  look: () => ({ form: 'rows' }),
  component: Flyout,
}
