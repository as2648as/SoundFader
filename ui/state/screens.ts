/** 主視窗與系統匣小面板各有一份的內容：要看到什麼、怎麼擺。核心把主畫面的放在外層，小面板的放在 `flyout`。 */
import type { Snapshot } from './api.ts'

/** 哪一個畫面。 */
export type ScreenName = 'main' | 'flyout'

interface PerScreen {
  flyout: object
}

const on = <T extends PerScreen>(item: T): T => ({ ...item, ...item.flyout })
const onAll = <T extends PerScreen>(items: Record<string, T>) => Object.fromEntries(Object.entries(items).map(([id, item]) => [id, on(item)]))

/** 這個畫面看到的狀態；其他程式不必分辨是哪一個畫面。 */
export function seenOn(screen: ScreenName, snapshot: Snapshot): Snapshot {
  if (screen === 'main') return snapshot
  const { groups, faders, remembered } = snapshot
  return { ...on(snapshot), groups: onAll(groups), faders: onAll(faders), remembered: on(remembered) }
}

/** 只改一個畫面的那一份。 */
export const changedOn = <T extends PerScreen>(screen: ScreenName, item: T, change: Partial<T['flyout']>): T =>
  screen === 'main' ? { ...item, ...change } : { ...item, flyout: { ...item.flyout, ...change } }
