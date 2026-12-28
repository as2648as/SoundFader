/** 總覽的群組有哪些推桿，以及要顯示哪些。 */
import type { Fader, Group } from '../layout-plugins/api.ts'
import type { ChannelView, GroupView } from '../state/view.ts'

/** 排法沒有挑選時：展開顯示全部，折疊只顯示總輸出。 */
const isShownByDefault = (folded: boolean, isMaster: boolean) => isMaster || !folded

/**
 * 畫面、大小與標題的數量都依這裡的結果。
 * `picked` 是排法挑選的推桿，依它的順序顯示；沒有挑選時用預設的。
 */
export function splitFaders<T extends Pick<ChannelView, 'id' | 'isMaster' | 'hidden'>>(
  { folded, channels }: { folded: boolean; channels: readonly T[] },
  picked?: readonly string[],
) {
  const shown = picked
    ? [
        ...picked.flatMap((id) => channels.find((channel) => channel.id === id) ?? []),
        // 編輯版面時列出的隱藏推桿不交給排法，展開時接在最後面
        ...channels.filter(({ hidden }) => hidden && !folded),
      ]
    : channels.filter(({ isMaster }) => isShownByDefault(folded, isMaster))
  return {
    shown,
    /** 看不到的推桿，由標題提示數量與狀態。 */
    concealed: channels.filter((channel) => !shown.includes(channel)),
    /** 折疊後只剩總輸出，名稱已經在群組標題，可以畫得比較小。 */
    masterOnly: folded && shown.every(({ isMaster }) => isMaster),
  }
}

/** 排法沒有挑選時，告訴它目前顯示哪些推桿。 */
export const defaultShown = ({ folded, faders }: Pick<Group, 'folded' | 'faders'>): string[] =>
  faders.filter(({ master }) => isShownByDefault(folded, master)).map(({ id }) => id)

type Source = Pick<GroupView, 'absent'> & {
  channels: readonly Pick<ChannelView, 'id' | 'isMaster' | 'muted' | 'soloed' | 'idle' | 'missing' | 'hidden'>[]
}

/** 交給排法的推桿。不含音量，音量改變時才不會重新排列。 */
export const fadersOf = ({ absent, channels }: Source): Fader[] =>
  channels
    .filter(({ hidden }) => !hidden)
    .map(({ id, isMaster, muted, soloed, idle, missing }) => ({
      id,
      master: isMaster,
      muted: muted === true,
      soloed,
      idle,
      missing: absent || missing !== null,
    }))
