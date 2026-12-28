/** 總覽的群組有哪些推桿，以及要顯示哪些。 */
import type { Fader } from '../layout-plugins/api.ts'
import type { ChannelView, GroupView } from '../state/view.ts'

/**
 * 折疊時只顯示總輸出，這是排法沒有指定時的預設值。
 * 畫面、大小與標題的數量都依這裡的結果，要改成由排法指定時只需要改這裡。
 */
export function splitFaders<T extends Pick<ChannelView, 'isMaster'>>({ folded, channels }: { folded: boolean; channels: readonly T[] }) {
  const isShown = ({ isMaster }: T) => isMaster || !folded
  return {
    shown: channels.filter(isShown),
    /** 看不到的推桿，由標題提示數量與狀態。 */
    concealed: channels.filter((channel) => !isShown(channel)),
  }
}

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
