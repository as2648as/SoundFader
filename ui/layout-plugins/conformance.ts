/** 每種排法都要通過的檢查；測試、檢查指令與 Web Worker 用同一組輸入。 */
import { isInSection, lookProblem, prepare, problemOf, runChange, runLook, runSelect, shownOptions, type Unsized } from '../layout/arranging.ts'
import { fadersOf } from '../layout/group-faders.ts'
import { barSize } from '../style-plugins/kit/bar-size.ts'
import type { StripSize } from '../layout/group-size.ts'
import type { Action, ActionItem, Box, Change, Group, Input, Json, LayoutPlugin, OptionValue, Result, SelectInput } from './api.ts'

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

function group(index: number, count: number, folded: boolean): Unsized['groups'][number] {
  const channels = Array.from({ length: count }, (_, order) => ({
    id: `g${index}-${order}`,
    isMaster: order === count - 1,
    muted: order % 2 === 0,
    soloed: order % 5 === 1,
    idle: order % 4 === 3,
    missing: order % 7 === 4 ? ('removed' as const) : null,
    hidden: false,
  }))
  // 只有總輸出的不能展開
  const foldable = count > 1
  return { id: `g${index}`, folded: folded || !foldable, foldable, faders: fadersOf({ absent: false, channels }), data: null }
}

const isMasterOnly = ({ folded, faders, shown }: Pick<Group, 'folded' | 'faders' | 'shown'>) =>
  folded && shown.every((id) => faders.find((fader) => fader.id === id)!.master)

/** 有按鈕時，按鈕區需要的大小。 */
const PADS = { width: 300, height: 120 }

/** 大小依直條的樣式計算；推桿換成別的樣式時只有數字不同。 */
const stripSize = (master: boolean, iconOnly: boolean): StripSize => (situation) => barSize({ ...situation, master, iconOnly })

/** 和主程式一樣，先讓排法挑選推桿，再依挑選的填上大小；挑選不正確時用預設的，由另一項檢查列出原因。 */
export function sized(plugin: LayoutPlugin, input: Unsized): Input {
  const { form, faderHeight } = runLook(plugin, input.options).look
  const fixed = { vertical: form === 'strips' ? faderHeight : null, horizontal: form === 'rows' ? faderHeight : null }
  return prepare(plugin, input, (id, picked, folded) => {
    const { faders } = input.groups.find((one) => one.id === id)!
    const sizes = new Map(faders.map(({ id, master }, index) => [id, stripSize(master, index % 3 === 2)]))
    const shown = picked ?? faders.filter(({ master }) => master || !folded).map((fader) => fader.id)
    return {
      strips: shown.map((fader) => sizes.get(fader)!),
      masterOnly: isMasterOnly({ faders, folded, shown }),
      fixed,
    }
  }).input
}

/** `select` 收到的內容，沒有大小。 */
export const selectInputOf = ({ options, shared, groups }: Unsized): SelectInput => ({
  options,
  shared,
  groups: groups.map(({ id, folded, foldable, faders, data }) => ({ id, folded, foldable, faders, data })),
})

/** 選項的每一種組合；數字用兩端與預設值。沒有列出來的選項用預設值，不必再各試一次。 */
function optionSets(plugin: LayoutPlugin): Record<string, OptionValue>[] {
  const { options = [] } = plugin
  const usual = Object.fromEntries(options.map((option) => [option.id, option.default]))
  return options.reduce<Record<string, OptionValue>[]>(
    (sets, option) => {
      const values: OptionValue[] =
        option.type === 'choice'
          ? option.items.map(({ id }) => id)
          : option.type === 'switch'
            ? [false, true]
            : option.type === 'text'
              ? ['', option.default]
              : [option.min, option.default, option.max]
      return sets.flatMap((set) => (shownOptions(options, set).includes(option) ? values.map((value) => ({ ...set, [option.id]: value })) : [set]))
    },
    [usual],
  )
}

export function casesFor(plugin: LayoutPlugin): Case[] {
  const cases: Case[] = []
  for (const options of optionSets(plugin)) {
    for (const [width, height] of AREAS) {
      for (const counts of GROUPS) {
        for (const [fold, isFolded] of Object.entries(FOLDS)) {
          for (const pads of plugin.pads === 'own' ? [null, PADS] : [null]) {
            const groups = counts.map((count, index) => group(index, count, isFolded(index)))
            const area = { width, height }
            cases.push({
              name: `${width} x ${height}, ${counts.length} groups, fold ${fold}, ${pads ? 'pads, ' : ''}${JSON.stringify(options)}`,
              input: sized(plugin, { area, gap: 10, options, groups, shared: null, pads }),
            })
          }
        }
      }
    }
  }
  return cases
}

/** 每個群組與共用的內容都看不懂。 */
export const brokenCases = (plugin: LayoutPlugin, { name, input }: Case): Case[] =>
  BROKEN.map((data) => {
    const groups = input.groups.map((one) => ({ ...one, data: structuredClone(data) }))
    return {
      name: `${name}, data ${JSON.stringify(data).slice(0, 40)}`,
      input: sized(plugin, { ...input, groups, shared: structuredClone(data) }),
    }
  })

/** 量到的高度和估計的不同；每個群組差得不一樣多。 */
export const measured = (input: Input): Input => ({
  ...input,
  groups: input.groups.map((one, index) => {
    const taller = (sizes: Group['forms']): Group['forms'] => Object.fromEntries(Object.entries(sizes).map(([form, { min, natural, max }]) => {
      const height = natural.height + ((index * 37) % 90)
      // 橫向在群組裡捲動，最矮的高度不變；其他的只有操作區可以縮短
      const isScrolled = form === 'rows' && min.height < natural.height
      const least = isScrolled ? min.height : height - (natural.height - min.height)
      return [form, { min: { ...min, height: least }, natural: { ...natural, height }, max: { ...max, height: Math.max(max.height, height) } }]
    }))
    return { ...one, forms: taller(one.forms), ...(one.foldedForms && { foldedForms: taller(one.foldedForms) }) }
  }),
})

/** 插件宣告的每一種動作，包含超出範圍的位置。標示不能移動與縮放時，主程式不會送出這些動作。 */
export function actionsFor(plugin: LayoutPlugin, input: Input): Action[] {
  const { edit: declared = {}, actions: own = [] } = plugin
  const { groups, area } = input
  const edit = plugin.arrange(input).locked ? { ...declared, move: undefined, resize: false } : declared
  const actions: Action[] = []
  const keysOf = (wanted: ActionItem['scope']) => own.filter(({ scope }) => scope === wanted).map(({ key }) => key)
  for (const key of keysOf('overview')) actions.push({ kind: 'action', key })
  for (const { id, foldable } of groups) {
    if (edit.toggle && foldable) actions.push({ kind: 'toggle', id })
    for (const key of keysOf('group')) actions.push({ kind: 'action', key, id })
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
export function applied(plugin: LayoutPlugin, input: Input, { data = {}, shared = input.shared, order, folded = {} }: Change): Input {
  const groups = input.groups.map((one) => ({ ...one, data: data[one.id] ?? (one.id in data ? null : one.data), folded: folded[one.id] ?? one.folded }))
  if (order) groups.sort((a, b) => order.indexOf(a.id) - order.indexOf(b.id))
  return sized(plugin, { ...input, groups, shared })
}

/** 前面的群組不能排到後面的右下方；橫向每欄、每個區塊各自保留順序。 */
function orderProblem(plugin: LayoutPlugin, { groups, options }: Input, { boxes, copies = {}, sections = [] }: Result): string | null {
  const isVertical = runLook(plugin, options).look.form === 'strips'
  const sectionOf = (box: Box) => sections.findIndex((section) => isInSection(box, section))
  // 展開的群組的副本，和折疊的群組一起比較
  const placed = groups.flatMap(({ id, folded }) => [
    { id, folded, box: boxes[id] },
    ...(Object.hasOwn(copies, id) ? [{ id, folded: true, box: copies[id] }] : []),
  ])
  for (const [index, later] of placed.entries()) {
    const before = placed.slice(0, index).find(({ folded, box: a }) => {
      const b = later.box
      const sameColumn = isVertical || a.x === b.x
      return folded === later.folded && sectionOf(a) === sectionOf(b) && sameColumn && a.x >= b.x && a.y >= b.y
    })
    if (before) return `${later.id} 排到 ${before.id} 前面`
  }
  return null
}

export function resultProblem(plugin: LayoutPlugin, input: Input, result: Result): string | null {
  return problemOf(input, result) ?? (plugin.edit?.move === 'free' ? null : orderProblem(plugin, input, result))
}

/** 傳入凍結的內容，改到就會拋出錯誤。已經凍結的裡面也凍結過了，不必再看。 */
function frozen<T>(value: T): T {
  if (value !== null && typeof value === 'object' && !Object.isFrozen(value)) {
    Object.values(value).forEach(frozen)
    Object.freeze(value)
  }
  return value
}

const json = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T

/** 內容相同；欄位的順序不影響。 */
const isSame = (a: unknown, b: unknown): boolean => {
  if (Object.is(a, b)) return true
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) return false
  const keys = Object.keys(a)
  return (
    Array.isArray(a) === Array.isArray(b) &&
    keys.length === Object.keys(b).length &&
    keys.every((key) => Object.hasOwn(b, key) && isSame(a[key as never], b[key as never]))
  )
}

/** 有問題的情境與原因；一次列出全部，才看得出規律。 */
function problems(cases: Case[], check: (input: Input) => string | null): string[] {
  return cases.flatMap(({ name, input }) => {
    try {
      const problem = check(frozen(input))
      return problem === null ? [] : [`${name}：${problem}`]
    } catch (error) {
      return [`${name}：${String(error)}`]
    }
  })
}

const arrange = (plugin: LayoutPlugin, input: Input) => resultProblem(plugin, input, plugin.arrange(input))

/** `copy` 和 `input` 內容相同，但不是同一個物件。 */
function actionProblem(plugin: LayoutPlugin, input: Input, copy: Input, action: Action): string | null {
  try {
    const change = runChange(plugin, input, action)
    if (!isSame(plugin.change!(copy, action), plugin.change!(input, action))) return '再執行一次的結果不同'
    return arrange(plugin, frozen(applied(plugin, input, change)))
  } catch (error) {
    return String(error)
  }
}

/** 編輯與壞掉的內容每種輸入都要跑很多次，挑一部分。 */
const fewCases = (plugin: LayoutPlugin) => casesFor(plugin).filter((_, index) => index % 7 === 0)

/** 沒有回傳任何問題就是通過。 */
export const CHECKS: { name: string; run: (plugin: LayoutPlugin) => string[] }[] = [
  {
    name: '推桿怎麼畫_每一種選項都正確，重複執行的結果相同',
    run: (plugin) =>
      optionSets(plugin).flatMap((options) => {
        try {
          if (!plugin.look) return []
          const look = plugin.look(frozen(options))
          const problem = lookProblem(look) ?? (isSame(plugin.look(json(options)), look) ? null : '再執行一次的結果不同')
          return problem === null ? [] : [`${JSON.stringify(options)}：${problem}`]
        } catch (error) {
          return [`${JSON.stringify(options)}：${String(error)}`]
        }
      }),
  },
  {
    name: '挑選推桿_只挑群組裡的、不重複、至少一支，重複執行的結果相同，存的內容壞掉也一樣',
    run: (plugin) => {
      if (!plugin.select) return []
      const cases = [...casesFor(plugin), ...fewCases(plugin).flatMap((one) => brokenCases(plugin, one))]
      return problems(cases, (input) => {
        const actual = frozen(selectInputOf(input))
        const { problems: wrong } = runSelect(plugin, actual)
        if (wrong.length > 0) return wrong.join('、')
        return isSame(json(plugin.select!(json(actual))), plugin.select!(actual)) ? null : '再執行一次的結果不同，或不能轉成 JSON'
      })
    },
  },
  {
    name: '各種大小、折疊與選項_不重疊、不超出、保留順序，也不修改輸入',
    run: (plugin) => problems(casesFor(plugin), (input) => arrange(plugin, input)),
  },
  {
    name: '量到的高度和估計不同_寬度與呈現方式不變，結果仍然正確',
    run: (plugin) => {
      const shape = (input: Input) => {
        const { boxes, copies = {} } = plugin.arrange(input)
        return input.groups.flatMap(({ id }) => [boxes[id], ...(copies[id] ? [copies[id]] : [])].map(({ width, form }) => `${width} ${form}`)).join()
      }
      return problems(casesFor(plugin), (input) => {
        const actual = frozen(measured(input))
        return shape(input) === shape(actual) ? arrange(plugin, actual) : '寬度或呈現方式改變了'
      })
    },
  },
  {
    name: '重複執行與經過 JSON_結果相同',
    run: (plugin) =>
      problems(casesFor(plugin), (input) => {
        const result = plugin.arrange(input)
        if (!isSame(plugin.arrange(json(input)), result)) return '再執行一次的結果不同'
        return isSame(json(result), result) ? null : '結果不能轉成 JSON'
      }),
  },
  {
    name: '存的內容壞掉_仍然排得出來',
    run: (plugin) => problems(fewCases(plugin).flatMap((one) => brokenCases(plugin, one)), (input) => arrange(plugin, input)),
  },
  {
    name: '每一種動作_結果可以存檔，套用後仍然正確',
    run: (plugin) => {
      if (!plugin.change) return []
      const few = fewCases(plugin)
      return problems([...few, ...few.slice(0, 20).flatMap((one) => brokenCases(plugin, one))], (input) => {
        const copy = frozen(json(input))
        for (const action of actionsFor(plugin, input)) {
          const problem = actionProblem(plugin, input, copy, frozen(action))
          if (problem) return `${JSON.stringify(action)} ${problem}`
        }
        return null
      })
    },
  },
]
