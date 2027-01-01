/** 每個功能怎麼執行。有哪些功能、預設的按鍵與名稱由核心提供，見 crates/sf-core/src/shortcut.rs。 */
import type { Layout } from '../layout-plugins/api.ts'
import type { SettingIcon } from '../settings/parts/icons.ts'
import type { Panel } from '../state/panel.svelte.ts'
import type { ChannelView } from '../state/view.ts'

/** 功能需要畫面做的事。 */
export interface FeatureHost {
  panel: Panel
  /** 滑鼠指著的推桿；沒有時是鍵盤焦點所在的，都沒有時是 undefined。 */
  pointed: () => ChannelView | undefined
  /** 按著滑鼠，可能正在拖曳。 */
  pressing: () => boolean
  toggleEditing: () => void
  toggleSettings: () => void
  undoStep: () => void
  reload: () => void
}

/** `main` 是看得到主畫面；null 是被對話框、選單或教學蓋住。 */
export type Stage = 'main' | 'settings' | null

export interface FeatureEntry {
  icon: SettingIcon
  /** 在設定頁的哪一段；沒寫時在最上面。 */
  section?: 'faders' | 'layoutsPage'
  run: (host: FeatureHost) => void
  /** 這時才有作用，否則按鍵照常交給畫面。 */
  when?: (host: FeatureHost) => boolean
  /** `settings`：設定頁開著時也有作用；`always`：任何時候，包含正在輸入文字。沒寫時只在主畫面。 */
  scope?: 'settings' | 'always'
  /** 按住不放時重複執行。 */
  repeats?: true
  /** 已經開著它的畫面；從其他程式叫出視窗時不必再執行，否則會關掉。 */
  isShown?: (host: FeatureHost, stage: Stage) => boolean
}

const LAYOUT = /^layout(\d)$/

/** 「切換到第幾個排法」的功能是工具列上的哪一個；沒有那麼多，或不是這種功能時是 undefined。 */
export function layoutAt({ layouts }: Panel, id: string): Layout | undefined {
  const number = LAYOUT.exec(id)?.[1]
  return number === undefined ? undefined : layouts[Number(number) - 1]
}

const switchLayout = (id: string): FeatureEntry => ({
  icon: 'view-dashboard-outline',
  section: 'layoutsPage',
  run: ({ panel }) => {
    const layout = layoutAt(panel, id)
    if (layout) panel.look.chooseLayout(layout.id)
  },
})

export const FEATURES: Record<string, FeatureEntry> = {
  edit: {
    icon: 'pencil-outline',
    scope: 'settings',
    isShown: ({ panel }, stage) => panel.editor.active && stage === 'main',
    run: (host) => host.toggleEditing(),
  },
  undo: {
    icon: 'undo',
    repeats: true,
    when: ({ panel, pressing }) => panel.editor.active && !pressing(),
    run: (host) => host.undoStep(),
  },
  settings: {
    icon: 'cog',
    scope: 'settings',
    isShown: (_, stage) => stage === 'settings',
    run: (host) => host.toggleSettings(),
  },
  window: { icon: 'application-outline', scope: 'settings', run: ({ panel }) => panel.toggleWindow() },
  mute: {
    icon: 'volume-off',
    section: 'faders',
    run: ({ panel, pointed }) => {
      const channel = pointed()
      if (channel?.operable && channel.muted !== null) panel.setMute(channel.id, !channel.muted)
    },
  },
  solo: {
    icon: 'alpha-s-box-outline',
    section: 'faders',
    run: ({ panel, pointed }) => {
      const channel = pointed()
      if (channel?.operable && !channel.isMaster && panel.settings.soloButton) panel.setSolo(channel.id, !channel.soloed)
    },
  },
  ...Object.fromEntries(Array.from({ length: 9 }, (_, index) => `layout${index + 1}`).map((id) => [id, switchLayout(id)])),
  reload: { icon: 'restart', scope: 'always', run: (host) => host.reload() },
}
