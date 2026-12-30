/** 按鈕可以怎麼設定；和核心的檢查一致，介面才不會送出一定會被拒絕的內容。 */
import type { Action, Fader, Group, Option, Pad, PadSetup, Snapshot, Target } from './api.ts'

type Mode = Pad['mode']

export const MAX_OPTIONS = 8
export const MIN_OPTIONS = 2

/** 音量動作可以設定的範圍；最低代表沒有聲音。 */
export const LEVEL_RANGE = { volume: [-60, 12], adjust: [-60, 60] } as const

export const actionsOf = (pad: Pick<Pad, 'mode' | 'actions' | 'options'>): Action[] =>
  pad.mode === 'multi' ? pad.options.flatMap(({ actions }) => actions) : pad.actions

const isRisky = (action: Action, options: Snapshot['options']) =>
  action.type === 'option' && options[action.option]?.risky === true

/** 不能換成這種按法的原因。 */
export function blockedMode(actions: Action[], mode: Mode, options: Snapshot['options']): 'command' | 'risky' | null {
  // 指令沒有原狀可以恢復，也無法判斷目前是哪一個選項
  if (mode !== 'tap' && actions.some((action) => action.type === 'command')) return 'command'
  // 有風險的選項要再按一次確認，按住時沒有辦法確認
  if (mode === 'hold' && actions.some((action) => isRisky(action, options))) return 'risky'
  return null
}

/** 只有「按一下」可以切換；其他按法要有固定的結果，才能判斷燈號與恢復原狀。 */
function adapt(actions: Action[], mode: Mode): Action[] {
  if (mode === 'tap') return actions
  return actions
    .filter((action) => mode !== 'multi' || action.type !== 'adjust')
    .map((action) => ('value' in action && action.value === 'toggle' ? { ...action, value: 'on' } : action))
}

/** 換按法時，盡量保留原本的動作。`names` 是新的多選項按鈕前兩個選項的名稱。 */
export function changeMode(
  pad: Pick<PadSetup, 'mode' | 'confirm' | 'actions' | 'options'>,
  mode: Mode,
  names: readonly [string, string],
): Pick<PadSetup, 'mode' | 'confirm' | 'actions' | 'options'> {
  const actions = adapt(pad.mode === 'multi' ? (pad.options[0]?.actions ?? []) : pad.actions, mode)
  const confirm = mode === 'tap' && pad.confirm
  if (mode !== 'multi') return { mode, confirm, actions, options: [] }
  return {
    mode,
    confirm,
    actions: [],
    options: [
      { name: names[0], actions },
      { name: names[1], actions: [] },
    ],
  }
}

export function moveUp<T>(list: readonly T[], index: number): T[] {
  const next = [...list]
  next.splice(index - 1, 0, ...next.splice(index, 1))
  return next
}

// ---- 動作的對象 ----

/** 這個動作可以控制的推桿。 */
export const canControl = (fader: Fader, type: 'mute' | 'volume' | 'adjust') =>
  type === 'mute' ? fader.mute !== null : fader.range !== null

/** 選單的值；還沒有選擇時是空的。 */
export function targetKey(target: Target): string {
  if (target.type === 'masters') return 'masters'
  if (target.type !== 'faders') return `${target.type}:${target.id}`
  const { ids } = target
  return ids.length === 0 ? '' : ids.length === 1 ? `fader:${ids[0]}` : 'several'
}

export function parseTarget(key: string): Target | null {
  if (key === 'masters') return { type: 'masters' }
  const [, type, id] = /^(fader|source|identity):(.+)$/.exec(key) ?? []
  if (type === 'fader') return { type: 'faders', ids: [id] }
  return type === 'source' || type === 'identity' ? { type, id } : null
}

// ---- 範本 ----

export type Template = Pick<PadSetup, 'mode' | 'actions' | 'options'>

/** 不知道哪一支推桿是什麼用途，所以由使用者選擇。 */
const BLANK: Target = { type: 'faders', ids: [] }

export type Aimed = Extract<Action, { target: Target }>

const isBlank = (action: Action): action is Aimed =>
  'target' in action && action.target.type === 'faders' && action.target.ids.length === 0

/** 還沒有選擇對象的動作；同一種動作的對象相同，只列一次。 */
export function blanksOf(template: Template): Aimed[] {
  const blanks = actionsOf(template).filter(isBlank)
  return blanks.filter((action, index) => blanks.findIndex(({ type }) => type === action.type) === index)
}

/** 把選好的對象填進還沒有選擇的動作。 */
export function aimed(template: Template, targets: Partial<Record<Aimed['type'], Target>>): Template {
  const fill = (actions: Action[]) =>
    actions.map((action) => (isBlank(action) ? { ...action, target: targets[action.type] ?? action.target } : action))
  return {
    ...template,
    actions: fill(template.actions),
    options: template.options.map((option) => ({ ...option, actions: fill(option.actions) })),
  }
}

const mute = (value: 'on' | 'off'): Action => ({ type: 'mute', target: BLANK, value })
const template = (mode: Mode, actions: Action[]): Template => ({ mode, actions, options: [] })

export type TemplateName = 'blank' | 'multi' | 'meeting' | 'talk' | 'duck' | 'night'

/** 範本決定按法與動作。總推桿只有一支，直接帶入；其他對象留給使用者選擇。 */
export function templates(
  data: Snapshot,
  group: Group | undefined,
  optionNames: readonly [string, string, string],
): Record<TemplateName, Template> {
  const master = group?.faders.find((id) => data.faders[id].master && data.faders[id].range)
  const overall = (db: number): Action => ({ type: 'volume', target: master ? { type: 'faders', ids: [master] } : BLANK, db })
  const choice = (index: 0 | 1 | 2, db: number, value: 'on' | 'off') => ({
    name: optionNames[index],
    actions: [overall(db), mute(value)],
  })
  return {
    blank: template('tap', []),
    multi: {
      mode: 'multi',
      actions: [],
      options: [choice(0, 0, 'off'), choice(1, 0, 'on'), choice(2, -20, 'off')],
    },
    meeting: template('toggle', [mute('on'), { type: 'volume', target: BLANK, db: -20 }]),
    talk: template('hold', [mute('off')]),
    duck: template('hold', [{ type: 'adjust', target: BLANK, by: -12 }]),
    night: template('tap', [overall(-20)]),
  }
}

/** 可以選的項目；沒有授權或裝置不支援的已經隱藏。 */
export const usableItems = (option: Option) => option.items.filter(({ hidden }) => !hidden)

/** 把插件選項的每個項目做成一個選項。 */
export const optionTemplate = (option: Option, nameOf: (item: Option['items'][number]) => string): Template => ({
  mode: 'multi',
  actions: [],
  options: usableItems(option).slice(0, MAX_OPTIONS).map((item) => ({
    name: nameOf(item),
    actions: [{ type: 'option', option: option.id, item: item.id }],
  })),
})
