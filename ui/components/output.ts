import { t } from '../i18n/index.svelte.ts'
import type { GroupView } from '../state/view.ts'

/** 滑鼠提示與無障礙名稱：完整名稱，裝置不在時加上說明。 */
export const outputTitle = ({ name, absent }: GroupView) => (absent ? `${name} · ${t('removed')}` : name)

/** 代表輸出的標示看總輸出有沒有過載，和旁邊的音量表一致；沒有總輸出時是空的。 */
export const masterIds = ({ channels }: GroupView) => channels.filter(({ isMaster }) => isMaster).map(({ id }) => id)
