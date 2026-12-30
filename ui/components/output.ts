import { t } from '../i18n/index.svelte.ts'
import type { GroupView } from '../state/view.ts'

/** 滑鼠提示與無障礙名稱：完整名稱，裝置不在時加上說明。 */
export const outputTitle = ({ name, absent }: GroupView) => (absent ? `${name} · ${t('removed')}` : name)

/** 任一個過載就算輸出過載的項目。 */
export const channelIds = (...groups: readonly GroupView[]) =>
  groups.flatMap(({ channels }) => channels.map((channel) => channel.id))
