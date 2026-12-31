/** 把推桿的狀態整理成樣式插件看到的內容。 */
import { t } from '../../i18n/index.svelte.ts'
import { formatDb } from '../../layout/fader.ts'
import type { ChannelView, Icon } from '../../state/view.ts'
import type { Channel, FaderStyle, Place, Shape } from '../../style-plugins/api.ts'
import { DEFAULT_ICON, ICONS, type IconName } from '../base/icons.ts'

export interface Situation {
  horizontal: boolean
  place: Place
  twoLines: boolean
  /** 使用者要顯示獨奏按鈕。 */
  soloButton: boolean
  /** 樣式有沒有獨奏按鈕。 */
  solo: FaderStyle['solo']
  overload: boolean
  hovered: boolean
  dragging: boolean
  /** 行程幾 px，依它決定刻度的疏密；還沒量到時是 0。 */
  length: number
}

export const iconOf = (icon: Icon): Channel['icon'] =>
  icon.kind === 'image' ? { image: icon.url } : { path: ICONS[icon.name in ICONS ? (icon.name as IconName) : DEFAULT_ICON] }

/** 已格式化的 dB；沒有綁定來源時是說明文字。 */
export const levelText = ({ db, missing }: Pick<ChannelView, 'db' | 'missing'>) =>
  missing === 'unlinked' ? t('unlinked') : db === null ? '—' : formatDb(db)

/** 沒有音量可以調整：軟體離線，或還沒有音量。 */
export const isLocked = ({ enabled, db }: Pick<ChannelView, 'enabled' | 'db'>) => !enabled || db === null

/** 現在可以調整音量；編輯版面時不行，但外觀不變。 */
export const canSetLevel = ({ operable, db }: Pick<ChannelView, 'operable' | 'db'>) => operable && db !== null

export const channelOf = (view: ChannelView, { soloButton, solo, length, ...situation }: Situation): Channel => {
  const { db, missing, isMaster, scale } = view
  const soloSpace = soloButton && solo === 'button'
  return {
    ...situation,
    title: view.title,
    icon: iconOf(view.icon),
    titleStyle: view.titleStyle,
    color: view.color,
    master: isMaster,
    position: scale.positionOf(db ?? -Infinity),
    zero: scale.positionOf(0),
    reach: scale.positionOf(view.maxDb),
    ticks: scale.ticks(length).map(scale.positionOf),
    level: levelText(view),
    lanes: view.lanes,
    hasMute: view.muted !== null,
    hasSolo: soloSpace && !isMaster,
    soloSpace,
    muted: view.muted === true,
    soloed: view.soloed,
    silent: view.silent,
    disabled: isLocked(view),
    idle: view.idle,
    absent: missing !== null || view.hidden,
  }
}

/** 內容相同就不必更新畫面。陣列與圖示每次都是新的物件，所以轉成文字比較。 */
export function isSameChannel(a: Channel, b: Channel): boolean {
  return (Object.keys(a) as (keyof Channel)[]).every((name) => {
    const [x, y] = [a[name], b[name]]
    return x === y || (typeof x === 'object' && JSON.stringify(x) === JSON.stringify(y))
  })
}

export const shapeOf = (
  { isMaster, titleStyle }: Pick<ChannelView, 'isMaster' | 'titleStyle'>,
  situation: Omit<Shape, 'master' | 'iconOnly'>,
): Shape => ({ ...situation, master: isMaster, iconOnly: titleStyle === 'icon' })
