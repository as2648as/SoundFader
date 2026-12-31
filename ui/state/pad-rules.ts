/** 按鈕的功能怎麼組成：往裡面走、換掉其中一個、要不要確認，以及常見用途的內容。 */
import { groupsOf, masterOf } from './master.ts'
import { MASTERS, type Change, type Fader, type Fn, type Item, type Option, type Path, type Problem, type Snapshot, type Target } from './api.ts'

/** 音量可以設定的範圍，單位 dB；`db` 的最低代表沒有聲音，最高依對象的上限，見 {@link levelRange}。 */
export const LEVEL_RANGE = { db: [-60, 12], by: [-60, 60] } as const

/** 最長等 24 小時。 */
export const MAX_WAIT = 86_400

// ---- 功能的結構 ----

/** 裡面的功能，依順序。 */
export const childrenOf = (fn: Fn): readonly Fn[] =>
  fn.type === 'sequence' ? fn.steps : fn.type === 'choose' ? fn.choices.map((choice) => choice.function) : []

export const functionAt = (fn: Fn, path: Path): Fn | undefined =>
  path.reduce<Fn | undefined>((at, index) => at && childrenOf(at)[index], fn)

/** 換掉其中一個功能，其他不變。 */
export function replaceAt(fn: Fn, path: Path, next: Fn): Fn {
  const [index, ...rest] = path
  if (index === undefined) return next
  const inside = replaceAt(childrenOf(fn)[index], rest, next)
  if (fn.type === 'sequence') return { ...fn, steps: fn.steps.with(index, inside) }
  if (fn.type === 'choose') return { ...fn, choices: fn.choices.with(index, { ...fn.choices[index], function: inside }) }
  return fn
}

/** 把一項移到另一個位置。 */
export function moved<T>(list: readonly T[], from: number, to: number): T[] {
  const next = [...list]
  next.splice(to, 0, ...next.splice(from, 1))
  return next
}

export const startsWith = (path: Path, start: Path) => start.every((step, index) => path[index] === step)

/** 第幾步或第幾個選項裡的問題；放錯位置比找不到對象先說明，因為整顆按鈕都不能按。 */
export function problemIn(problems: readonly Problem[], path: Path): Problem['reason'] | null {
  const inside = problems.filter(({ at }) => startsWith(at, path))
  return (inside.find(({ reason }) => reason !== 'missing') ?? inside[0])?.reason ?? null
}

/** 這一次按下就會執行到的內容；開啟選單時還沒執行裡面的。 */
const runsNow = (fn: Fn): readonly Fn[] => (fn.type === 'choose' && !fn.next ? [] : childrenOf(fn))

/** 一定要再按一次確認的原因：內容有風險，或裡面有要確認的。 */
export function mustConfirm(fn: Fn, data: Pick<Snapshot, 'options' | 'commands'>): 'risky' | 'inside' | null {
  const isRisky = (one: Fn): boolean =>
    (one.type === 'command' && data.commands[one.command]?.risky === true) ||
    (one.type === 'set' && one.items.some((item) => 'option' in item && data.options[item.option]?.risky === true)) ||
    runsNow(one).some(isRisky)
  const asks = (one: Fn): boolean => one.confirm === true || runsNow(one).some(asks)
  return isRisky(fn) ? 'risky' : runsNow(fn).some(asks) ? 'inside' : null
}

// ---- 調整的對象 ----

/** 現在對應到哪些推桿。 */
export const fadersOf = (target: Target, faders: Snapshot['faders']): Fader[] =>
  'kind' in target
    ? Object.values(faders).filter((fader) => fader.kinds.includes(target.kind))
    : target.faders.map((id) => faders[id]).filter((fader) => fader !== undefined)

/** 對象裡有一支可以調得更高時，就能設到那麼高；其他的執行時各自停在自己的上限。 */
export function levelRange(how: 'db' | 'by', aimed: readonly Fader[]): readonly [min: number, max: number] {
  const [min, max] = LEVEL_RANGE[how]
  if (how === 'by') return [min, max]
  return [min, Math.max(max, ...aimed.map(({ range }) => (typeof range?.max === 'number' ? range.max : max)))]
}

/** 對象在選單裡的值。 */
export const targetKey = (target: Target): string =>
  'kind' in target ? `kind:${target.kind}` : `faders:${target.faders.join('\n')}`

export function parseTarget(key: string): Target {
  const at = key.indexOf(':')
  const value = key.slice(at + 1)
  return key.startsWith('kind:') ? { kind: value } : { faders: value.split('\n') }
}

/** 換成另一個對象，要做的事不變。 */
export function retarget(item: Target & Change, target: Target): Item {
  const { db, by, mute } = item
  return { ...target, ...(db !== undefined && { db }), ...(by !== undefined && { by }), ...(mute !== undefined && { mute }) }
}

/** 可以選的項目；沒有授權或裝置不支援的已經隱藏。 */
export const usableItems = (option: Option) => option.items.filter(({ hidden }) => !hidden)

// ---- 常見的用途：都只是幾種功能填好內容 ----

export const EMPTY: Extract<Fn, { type: 'set' }> = { type: 'set', until: 'stay', items: [] }

const HALF_HOUR = 1800
const QUIET = -20

export const COMMON_USES = ['mute', 'talk', 'volume', 'several', 'capture', 'choose', 'sequence', 'wait'] as const
export type CommonUse = (typeof COMMON_USES)[number]

/** 先帶入目前輸出的推桿，多半就是要控制的；使用者接著可以改。 */
export function commonUse(use: CommonUse, data: Snapshot, shown: string | null, names: readonly [string, string, string]): Fn {
  const group = data.groups[shown ?? '']
  const all = [...(group?.faders ?? []).map((id) => data.faders[id]), ...Object.values(data.faders)]
  const usable = all.filter((fader) => fader?.listed && !fader.hidden && fader.mute !== null && fader.range !== null)
  const members = usable.filter(({ master }) => !master)
  const [first = members[0] ?? usable[0], second = first] = members.filter((fader) => fader.group === group?.id)
  const overall = (group && masterOf(data.faders, group)) ?? usable.find(({ master }) => master) ?? first
  const on = (fader: Fader | undefined, change: Change): Item[] => (fader ? [{ faders: [fader.id], ...change }] : [])
  const kind = first?.kinds[0]

  switch (use) {
    case 'mute':
      return { type: 'set', until: 'press', items: kind ? [{ kind, mute: true }] : on(first, { mute: true }) }
    case 'talk':
      return { type: 'set', until: 'release', items: on(first, { mute: false }) }
    case 'volume':
      return { type: 'set', until: 'stay', items: on(overall, { db: QUIET }) }
    case 'several':
      return {
        type: 'set',
        until: 'press',
        items: [...on(first, { mute: true }), ...(second === first ? [] : on(second, { db: QUIET }))],
      }
    case 'capture':
      return { ...EMPTY, capture: true }
    case 'choose': {
      const choice = (name: string, db: number, mute: boolean) => ({
        name,
        function: { type: 'set', until: 'stay', items: [...on(overall, { db }), ...(first === overall ? [] : on(first, { mute }))] } as Fn,
      })
      return { type: 'choose', choices: [choice(names[0], 0, false), choice(names[1], 0, true), choice(names[2], QUIET, false)] }
    }
    case 'sequence':
      return {
        type: 'sequence',
        steps: [
          { type: 'set', until: 'stay', items: on(overall, { db: QUIET }) },
          { type: 'wait', seconds: HALF_HOUR },
          { type: 'set', until: 'stay', items: [{ kind: MASTERS, mute: true }] },
        ],
      }
    case 'wait':
      return { type: 'wait', seconds: HALF_HOUR }
  }
}

/** 目前輸出與整個插件的選項；其他輸出的可以在「調整」裡選。 */
export const optionsFor = (data: Snapshot, shown: string | null): Option[] =>
  Object.values(data.options).filter(
    (option) =>
      usableItems(option).length > 0 &&
      (option.targets.length === 0 ||
        groupsOf(data, option).some(({ id }) => id === shown) ||
        option.targets.some((id) => data.faders[id]?.group === shown)),
  )

/** 把插件選項的每個項目做成一個選項。 */
export const optionUse = (option: Option, nameOf: (item: Option['items'][number]) => string): Fn => ({
  type: 'choose',
  choices: usableItems(option).map((item) => ({
    name: nameOf(item),
    function: { type: 'set', until: 'stay', items: [{ option: option.id, item: item.id }] },
  })),
})

export const switchUse = (id: string): Fn => ({ type: 'set', until: 'press', items: [{ switch: id, on: true }] })

/** 更換功能。換成可以放別的功能時，原本的放進去，不必重做；`names` 是兩個選項的名稱。 */
export function changeTo(current: Fn, next: Fn, names: readonly [string, string]): Fn {
  const hasContent = current.type === 'set' ? current.items.length > 0 : childrenOf(current).length === 0
  if (!hasContent) return next
  if (next.type === 'sequence') return { ...next, steps: [current] }
  if (next.type !== 'choose') return next
  return { ...next, choices: [{ name: names[0], function: current }, { name: names[1], function: EMPTY }] }
}
