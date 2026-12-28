/** 每種排法都要通過的檢查；測試與 Web Worker 用同一組輸入。 */
import { problemOf } from '../layout/arranging.ts'
import { fadersOf, splitFaders } from '../layout/group-faders.ts'
import { formsOf, sizesOf } from '../layout/group-size.ts'
import type { Action, Change, Group, Input, Json, LayoutPlugin, OptionValue, Result } from './api.ts'

const AREAS = [
  [90, 200],
  [360, 230],
  [580, 330],
  [860, 450],
  [1140, 560],
  [1620, 900],
] as const

/** 每個群組有幾支推桿 (包含總輸出)；最後一種共 51 支。 */
const GROUPS = [[], [5], [5, 5, 3, 4], [1, 1, 1, 1], [5, 5, 3, 4, 2, 9, 1, 6, 12, 2, 1, 1]]

const FOLDS: Record<string, (index: number) => boolean> = {
  none: () => false,
  some: (index) => index % 2 === 1,
  all: () => true,
}

/** 看不懂的內容：別的版本、別的排法，或被改壞的存檔。 */
const BROKEN: Json[] = [
  0,
  '',
  'x'.repeat(1000),
  true,
  [],
  [[[[]]]],
  {},
  { x: null, y: 'left', w: -5, h: 1e308 },
  { x: -1e9, y: 1e9, width: 0, height: 0 },
  { vertical: { x: [], y: {} }, horizontal: 7, sizes: null, order: ['?'] },
]

export interface Case {
  name: string
  input: Input
}

function group(index: number, count: number, folded: boolean, fixed: number | null): Group {
  const channels = Array.from({ length: count }, (_, order) => ({
    id: `g${index}-${order}`,
    isMaster: order === count - 1,
    iconOnly: order % 3 === 2,
    muted: order % 2 === 0,
    soloed: order % 5 === 1,
    idle: order % 4 === 3,
    missing: order % 7 === 4 ? ('removed' as const) : null,
    hidden: false,
  }))
  const content = { strips: splitFaders({ folded, channels }).shown, folded, fixed: { vertical: fixed && fixed * 4, horizontal: fixed } }
  return { id: `g${index}`, folded, faders: fadersOf({ absent: false, channels }), forms: formsOf(content), data: null }
}

/** 選項的每一種組合；數字用兩端與預設值。 */
function optionSets({ options = [] }: LayoutPlugin): Record<string, OptionValue>[] {
  return options.reduce<Record<string, OptionValue>[]>(
    (sets, option) => {
      const values: OptionValue[] =
        option.type === 'choice'
          ? option.choices.map(({ value }) => value)
          : option.type === 'toggle'
            ? [false, true]
            : [option.min, option.default, option.max]
      return sets.flatMap((set) => values.map((value) => ({ ...set, [option.key]: value })))
    },
    [{}],
  )
}

export function casesFor(plugin: LayoutPlugin): Case[] {
  const cases: Case[] = []
  for (const options of optionSets(plugin)) {
    for (const direction of ['vertical', 'horizontal'] as const) {
      for (const [width, height] of AREAS) {
        for (const counts of GROUPS) {
          for (const [fold, isFolded] of Object.entries(FOLDS)) {
            for (const fixed of plugin.usesFaderHeight ? [null, 80] : [null]) {
              const groups = counts.map((count, index) => group(index, count, isFolded(index), fixed))
              cases.push({
                name: `${direction} ${width} x ${height}, ${counts.length} groups, fold ${fold}, height ${fixed}, ${JSON.stringify(options)}`,
                input: { area: { width, height }, gap: 10, direction, fixedHeight: fixed !== null, options, groups, shared: null },
              })
            }
          }
        }
      }
    }
  }
  return cases
}

/** 每個群組與共用的內容都看不懂。 */
export const brokenCases = ({ name, input }: Case): Case[] =>
  BROKEN.map((data) => ({
    name: `${name}, data ${JSON.stringify(data).slice(0, 40)}`,
    input: { ...input, groups: input.groups.map((one) => ({ ...one, data: structuredClone(data) })), shared: structuredClone(data) },
  }))

/** 量到的高度和估計的不同；每個群組差得不一樣多。 */
export const measured = (input: Input): Input => ({
  ...input,
  groups: input.groups.map((one, index) => {
    const content = { strips: [], folded: one.folded, fixed: { vertical: null, horizontal: null } }
    const forms = Object.entries(one.forms).map(([form, { min, natural, max }]) => {
      const height = natural.height + ((index * 37) % 90)
      const least = sizesOf(form as keyof Group['forms'], content, height).min.height
      return [form, { min: { ...min, height: least }, natural: { ...natural, height }, max: { ...max, height: Math.max(max.height, height) } }]
    })
    return { ...one, forms: Object.fromEntries(forms) }
  }),
})

/** 插件宣告支援的每一種動作，包含超出範圍的。 */
export function actionsFor({ edit = {} }: LayoutPlugin, { groups, area }: Input): Action[] {
  const actions: Action[] = edit.reset ? [{ kind: 'reset' }] : []
  for (const { id } of groups) {
    if (edit.move === 'free') {
      for (const [x, y] of [[0, 0], [area.width / 2, 130], [-500, -500], [9000, 9000]]) actions.push({ kind: 'move', id, x, y })
    }
    if (edit.resize) {
      for (const [width, height] of [[0, 0], [area.width / 2, 300], [9000, 9000]]) actions.push({ kind: 'resize', id, width, height })
    }
    for (const resize of [...(edit.move === 'free' ? [false] : []), ...(edit.resize ? [true] : [])]) {
      for (const by of [-1, 1] as const) {
        actions.push({ kind: 'step', id, dx: by, dy: 0, resize }, { kind: 'step', id, dx: 0, dy: by, resize })
      }
    }
    if (edit.direction) {
      for (const direction of ['vertical', 'horizontal'] as const) actions.push({ kind: 'direction', id, direction })
    }
  }
  return actions
}

/** 套用編輯的結果，和主程式存檔後再讀回來相同。 */
export function applied(input: Input, { data = {}, shared = input.shared, order }: Change): Input {
  const groups = input.groups.map((one) => (Object.hasOwn(data, one.id) ? { ...one, data: data[one.id] } : one))
  if (order) groups.sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id))
  return { ...input, groups, shared }
}

/** 前面的群組不能排到後面的右下方；橫向每欄各自保留順序。 */
function orderProblem({ direction, groups }: Input, { boxes }: Result): string | null {
  for (const [index, later] of groups.entries()) {
    const before = groups.slice(0, index).find(({ id, folded }) => {
      const [a, b] = [boxes[id], boxes[later.id]]
      const sameColumn = direction !== 'horizontal' || a.x === b.x
      return folded === later.folded && sameColumn && a.x >= b.x && a.y >= b.y
    })
    if (before) return `${later.id} 排到 ${before.id} 前面`
  }
  return null
}

export function resultProblem(plugin: LayoutPlugin, input: Input, result: Result): string | null {
  return problemOf(input, result) ?? (plugin.edit?.move === 'free' ? null : orderProblem(input, result))
}
