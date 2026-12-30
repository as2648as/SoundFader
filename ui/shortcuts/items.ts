/** 可以指定快捷鍵的項目，設定頁和按鈕的側欄讀同一份。 */
import { t } from '../i18n/index.svelte.ts'
import type { Pad, ShortcutReach } from '../state/api.ts'
import type { EditorHost } from '../state/editor.svelte.ts'

export interface ShortcutItem extends ShortcutReach {
  id: string
  name: string
  keys: string | null
  default: string | null
  /** 不能更改。 */
  fixed: boolean
}

export type ShortcutSource = Pick<EditorHost, 'data' | 'say' | 'request'>

export const featureItems = ({ data, say }: ShortcutSource): ShortcutItem[] =>
  data().features.map((one) => ({ ...one, name: say(one.name) }))

const UNSET = { keys: null, global: false, blocked: null, problem: null }

export const padItem = ({ id, text, shortcut }: Pad): ShortcutItem => ({
  id,
  name: text.trim() || t('name.untitled'),
  default: null,
  fixed: false,
  ...(shortcut ?? UNSET),
})

export const padItems = ({ data }: ShortcutSource): ShortcutItem[] => Object.values(data().pads).map(padItem)
