/** 把面板的狀態整理成插件從核心接口看到的內容。 */
import type { Text } from '../../layout-plugins/api.ts'
import type { FaderState, GroupState, HostState, PadState } from '../../layout-plugins/view.ts'
import { positionOf } from '../../layout/fader.ts'
import type { Option, Say, Snapshot } from '../../state/api.ts'
import type { ChannelView, GroupView, PadView } from '../../state/view.ts'
import { iconOf, isLocked, levelText } from '../fader/channel.ts'

export interface Shown {
  language: keyof Text
  groups: readonly GroupView[]
  selected: string | null
  pads: readonly PadView[]
  runnable: Runnable
  editing: HostState['editing']
  soloButton: boolean
  overloaded: ReadonlySet<string>
}

/** 可以用 `run` 操作的項目。 */
type Runnable = Pick<HostState, 'options' | 'switches' | 'commands' | 'scenes'>

const imageState = (image: string | null) => (image === null ? null : { image })

export function runnableOf(
  { options, switches, commands, scenes, plugins }: Pick<Snapshot, 'options' | 'switches' | 'commands' | 'scenes' | 'plugins'>,
  say: (say: Say) => string,
  /** 選項的小圖示的網址。 */
  imageOf: (option: Option) => string | null,
): Runnable {
  const provided = ({ id, name, plugin, enabled }: { id: string; name: Say; plugin: string; enabled: boolean }) => ({
    id,
    name: say(name),
    source: { id: plugin, name: say(plugins[plugin]?.name ?? '') },
    disabled: !enabled,
  })
  return {
    options: Object.values(options).map((option) => ({
      ...provided(option),
      shortName: say(option.shortName ?? option.name),
      targets: option.targets,
      items: option.items
        .filter(({ hidden }) => !hidden)
        .map(({ id, name, shortName, off }) => ({ id, name: say(name), shortName: say(shortName ?? name), off })),
      value: option.value,
      off: option.items.find(({ id }) => id === option.value)?.off ?? true,
      icon: imageState(imageOf(option)),
      accent: option.accent,
      pending: option.pending,
      risky: option.risky,
    })),
    switches: Object.values(switches).map((one) => ({ ...provided(one), on: one.on })),
    commands: Object.values(commands).map((one) => ({ ...provided(one), risky: one.risky })),
    scenes: scenes.map(({ id, name }) => ({ id, name })),
  }
}

const groupOf = (group: GroupView): GroupState => ({
  id: group.id,
  name: group.name,
  shortName: group.shortName,
  icon: iconOf(group.icon),
  titleStyle: group.titleStyle,
  source: group.source,
  folded: group.folded,
  foldable: group.foldable,
  hidden: group.hidden,
  offline: !group.online || group.absent,
  faders: group.channels.map(({ id }) => id),
  master: group.channels.find(({ isMaster }) => isMaster)?.id ?? null,
  badges: group.badges.map(({ id }) => id),
  options: group.titleOptions.map(({ id }) => id),
})

const faderOf = (group: string, view: ChannelView, soloButton: boolean, overload: boolean): FaderState => ({
  id: view.id,
  group,
  master: view.isMaster,
  name: view.title,
  icon: iconOf(view.icon),
  color: view.color,
  db: view.db,
  maxDb: view.maxDb,
  position: positionOf(view.db ?? -Infinity),
  level: levelText(view),
  muted: view.muted,
  hasSolo: soloButton && !view.isMaster,
  soloed: view.soloed,
  silent: view.silent,
  overload,
  disabled: isLocked(view),
  idle: view.idle,
  missing: view.missing !== null,
  hidden: view.hidden,
  locked: view.locked,
})

const padOf = (pad: PadView): PadState => ({
  id: pad.id,
  x: pad.x,
  y: pad.y,
  w: pad.w,
  h: pad.h,
  text: pad.text,
  color: pad.color,
  background: pad.background,
  mode: pad.mode,
  lamp: pad.lamp,
  mutes: pad.mutes,
  armed: pad.armed,
  disabled: !pad.enabled,
  options: pad.options,
  current: pad.current,
  opensMenu: pad.opensMenu,
})

export const stateOf = ({ language, groups, selected, pads, runnable, editing, soloButton, overloaded }: Shown): Omit<HostState, 'data'> => ({
  language,
  groups: groups.map(groupOf),
  selected,
  faders: Object.fromEntries(
    groups.flatMap((group) =>
      group.channels.map((view) => [view.id, faderOf(group.id, view, soloButton, overloaded.has(view.id))]),
    ),
  ),
  pads: pads.map(padOf),
  ...runnable,
  editing,
})

export const channelIn = ({ groups }: { groups: readonly GroupView[] }, id: string) =>
  groups.flatMap(({ channels }) => channels).find((channel) => channel.id === id)

/** 內容相同的部分沿用上一次的物件，插件才只需要更新有改變的地方。 */
export function reuse<T>(before: unknown, next: T): T {
  if (Object.is(before, next)) return next
  if (typeof before !== 'object' || typeof next !== 'object' || before === null || next === null) return next
  if (Array.isArray(before) !== Array.isArray(next)) return next
  const [was, now] = [before as Record<string, unknown>, next as Record<string, unknown>]
  const names = Object.keys(now)
  const merged = names.map((name) => [name, Object.hasOwn(was, name) ? reuse(was[name], now[name]) : now[name]] as const)
  if (Object.keys(was).length === names.length && merged.every(([name, value]) => Object.hasOwn(was, name) && Object.is(was[name], value))) {
    return before as T
  }
  return (Array.isArray(next) ? merged.map(([, value]) => value) : Object.fromEntries(merged)) as T
}
