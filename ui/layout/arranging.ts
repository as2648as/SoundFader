/** 只算位置的排法，主程式這一邊：執行排列插件、檢查結果，不正確時交給備援。 */
import type { Action, ActionItem, Box, Layout, Change, Group, Input, Json, LayoutPlugin, Look, Note, Option, OptionValue, Result, Section, SelectInput, Size, Text } from '../layout-plugins/api.ts'
import { defaultShown } from './group-faders.ts'
import { formsOf, type Content } from './group-size.ts'

/** 和核心的限制相同。 */
const MAX_DATA = 2048
const MAX_SHARED = 16384
const MAX_DEPTH = 16
/** 畫面會停住這麼久，就算太慢。 */
const MAX_MS = 500
/** 小數計算的誤差。 */
const TOLERANCE = 0.5
/** 區塊上方留給標題的高度，和 Overview 的樣式一致。 */
const SECTION_TITLE = 28

export const textOf = (text: Text, locale: keyof Text): string => text[locale] ?? text.en

/** 存檔的選項補上預設值；不認得或超出範圍的也改用預設值。 */
export function optionsOf(
  { options = [] }: Pick<LayoutPlugin, 'options'>,
  saved: Readonly<Record<string, unknown>> = {},
): Record<string, OptionValue> {
  return Object.fromEntries(
    options.map((option) => [option.id, accepts(option, saved[option.id]) ? saved[option.id] : option.default]),
  ) as Record<string, OptionValue>
}

/** 存檔的值可不可以用。數字不看間隔，才不會因為插件改了間隔就變回預設值；之後改的都會對齊。 */
export function accepts(option: Option, value: unknown): boolean {
  switch (option.type) {
    case 'choice':
      return option.items.some(({ id }) => id === value)
    case 'switch':
      return typeof value === 'boolean'
    case 'text':
      return typeof value === 'string' && [...value].length <= (option.maxLength ?? 1000)
    case 'number':
      if (value === 'auto') return option.auto !== undefined
      return Number.isFinite(value) && (value as number) >= option.min && (value as number) <= option.max
  }
}

/** 最接近而且符合範圍與間隔的數字；核心只接受這種。 */
export function nearest({ min, max, step = 1 }: { min: number; max: number; step?: number }, wanted: number): number {
  const steps = Math.round((Math.min(max, Math.max(min, wanted)) - min) / step)
  // 去掉小數相加的誤差
  return Number((min + Math.min(steps, Math.floor((max - min) / step + 1e-6)) * step).toFixed(6))
}

/** 依其他選項目前的值，要列出來的選項。 */
export const shownOptions = <One extends Pick<Option, 'when'>>(options: readonly One[] = [], values: Readonly<Record<string, unknown>>): One[] =>
  options.filter(({ when = {} }) => Object.entries(when).every(([id, value]) => values[id] === value))

/** 這個範圍現在可以執行的動作；有些只在編輯版面時列出來。 */
export const shownActions = ({ actions = [] }: Pick<Layout, 'actions'>, scope: ActionItem['scope'], editing: boolean): ActionItem[] =>
  actions.filter((action) => action.scope === scope && (editing || !action.edit))

const ALIGNS = ['left', 'center', 'right']

/** 推桿怎麼畫哪裡不正確；null 是可以使用。 */
export function lookProblem(look: unknown): string | null {
  if (typeof look !== 'object' || look === null) return 'look 要傳回物件'
  const { form = 'rows', align = 'center', faderHeight = null } = look as Look
  if (form !== 'strips' && form !== 'rows') return 'look 的 form 要是 strips 或 rows'
  if (!ALIGNS.includes(align)) return 'look 的 align 要是 left、center 或 right'
  return faderHeight === null || (Number.isFinite(faderHeight) && faderHeight > 0) ? null : `look 的 faderHeight 是 ${faderHeight}`
}

/** 執行排法決定推桿怎麼畫；不正確時用預設的，並傳回原因。 */
export function runLook(plugin: Pick<LayoutPlugin, 'look'>, options: Record<string, OptionValue>): { look: Required<Look>; problem: string | null } {
  const usual: Required<Look> = { form: 'rows', align: 'center', faderHeight: null }
  try {
    const look = plugin.look ? plugin.look(options) : {}
    const problem = lookProblem(look)
    return { look: problem === null ? { ...usual, ...look } : usual, problem }
  } catch (error) {
    return { look: usual, problem: String(error) }
  }
}

export type Picked = Record<string, string[]>

/** 挑選一個群組的推桿哪裡不正確；null 是可以使用。 */
function pickProblem({ groups }: SelectInput, id: string, picked: unknown): string | null {
  const group = groups.find((one) => one.id === id)
  if (!group) return `沒有 ${id}`
  if (!Array.isArray(picked) || picked.length === 0) return `${id} 至少要顯示一支推桿`
  if (new Set(picked).size !== picked.length) return `${id} 的推桿重複`
  const other: unknown = picked.find((fader) => !group.faders.some((one) => one.id === fader))
  return other === undefined ? null : `${id} 沒有推桿 ${String(other)}`
}

/** 執行排法挑選推桿；不正確的群組不列在 `picked`，改用預設的。算太久時拋出 {@link TooSlow}。 */
export function runSelect(plugin: LayoutPlugin, input: SelectInput): { picked: Picked; problems: string[] } {
  const picked: Picked = {}
  if (!plugin.select) return { picked, problems: [] }
  let result: unknown
  try {
    result = timed(() => plugin.select!(input))
  } catch (error) {
    if (error instanceof TooSlow) throw error
    return { picked, problems: [String(error)] }
  }
  if (typeof result !== 'object' || result === null) return { picked, problems: ['select 要傳回物件'] }
  const problems: string[] = []
  for (const [id, faders] of Object.entries(result)) {
    const problem = pickProblem(input, id, faders)
    if (problem === null) picked[id] = [...(faders as string[])]
    else problems.push(problem)
  }
  return { picked, problems }
}

/** 還沒有推桿大小的輸入。 */
export type Unsized = Omit<Input, 'groups'> & Pick<SelectInput, 'groups'>

/** 群組折疊或展開時要畫的內容；沒有挑選推桿時是預設的。 */
export type ContentOf = (id: string, picked: string[] | undefined, folded: boolean) => Content

/** 先挑選推桿，再依挑選的算出大小，組成 `arrange` 的輸入。`contents` 是目前要畫的內容。 */
export function prepare(
  plugin: LayoutPlugin,
  { groups, ...rest }: Unsized,
  contentOf: ContentOf,
): { input: Input; picked: Picked; problems: string[]; contents: Map<string, Content> } {
  const { options, shared } = rest
  const { picked, problems } = runSelect(plugin, { options, shared, groups })
  const contents = new Map(groups.map(({ id, folded }) => [id, contentOf(id, picked[id], folded)]))
  const complete = groups.map((group) => ({
    ...group,
    shown: picked[group.id] ?? defaultShown(group),
    forms: formsOf(contents.get(group.id)!),
    ...(group.folded
      ? { openForms: formsOf(contentOf(group.id, undefined, !group.foldable)) }
      : { foldedForms: formsOf(contentOf(group.id, undefined, true)) }),
  }))
  return { input: { ...rest, groups: complete }, picked, problems, contents }
}

/** 結果哪裡不正確；null 是可以使用。 */
export function problemOf({ area, groups, pads: needed }: Input, { height, boxes, copies = {}, sections = [], locked, note, pads }: Result): string | null {
  if (locked !== undefined && !locked?.en) return 'locked 要寫原因，至少要有英文 (en)'
  if (!Number.isFinite(height) || height < 0) return `整體高度是 ${height}`
  if (Object.keys(boxes).length !== groups.length) return '群組的數量不對'
  const placed: { id: string; box: Box }[] = []
  /** 沒有問題就記在 `placed`。 */
  const place = (id: string, box: Box, forms: Group['forms']): string | null => {
    const { x, y, form } = box
    if (![x, y, box.width, box.height].every(Number.isFinite)) return `${id} 的位置或大小不是數字`
    const sizes = Object.hasOwn(forms, form) ? forms[form] : undefined
    if (!sizes) return `${id} 不能用 ${form}`
    const { min } = sizes
    if (box.width < Math.min(min.width, area.width) - TOLERANCE || box.height < min.height - TOLERANCE) return `${id} 太小`
    if (x < -TOLERANCE || y < -TOLERANCE || x + box.width > area.width + TOLERANCE) return `${id} 超出區域`
    if (y + box.height > height + TOLERANCE) return `${id} 超出整體高度`
    const other = placed.find((one) => overlaps(box, one.box))
    if (other) return `${id} 和 ${other.id} 重疊`
    placed.push({ id, box })
    return null
  }
  for (const { id, forms } of groups) {
    const problem = Object.hasOwn(boxes, id) ? place(id, boxes[id], forms) : `少了 ${id}`
    if (problem !== null) return problem
  }
  for (const [id, box] of Object.entries(copies)) {
    const forms = groups.find((group) => group.id === id)?.foldedForms
    const problem = forms ? place(`${id} 的副本`, box, forms) : `copies 只能列展開的群組，不能有 ${id}`
    if (problem !== null) return problem
  }
  return (
    sectionProblem(area, height, sections, placed) ??
    (note === undefined ? null : noteProblem(area, height, note, sections, placed)) ??
    (pads === undefined ? null : padsProblem(area, height, pads, needed, [...placed.map(({ box }) => box), ...sections, ...(note ? [note] : [])]))
  )
}

type Rect = Size & { x: number; y: number }

const overlaps = (a: Rect, b: Rect) =>
  a.x + TOLERANCE < b.x + b.width &&
  b.x + TOLERANCE < a.x + a.width &&
  a.y + TOLERANCE < b.y + b.height &&
  b.y + TOLERANCE < a.y + a.height

/** 群組在區塊裡面，而且沒有蓋到標題。 */
export const isInSection = (box: Rect, { x, y, width, height }: Rect): boolean =>
  box.x >= x - TOLERANCE &&
  box.y >= y + SECTION_TITLE - TOLERANCE &&
  box.x + box.width <= x + width + TOLERANCE &&
  box.y + box.height <= y + height + TOLERANCE

function sectionProblem(area: Size, height: number, sections: Section[], placed: { id: string; box: Box }[]): string | null {
  if (!Array.isArray(sections)) return 'sections 要是陣列'
  for (const [index, section] of sections.entries()) {
    const { id, title, x, y } = section
    const name = `區塊 ${id}`
    if (typeof id !== 'string' || id === '') return '區塊沒有 id'
    if (typeof title?.en !== 'string') return `${name} 的 title 至少要有英文 (en)`
    if (![x, y, section.width, section.height].every(Number.isFinite)) return `${name} 的位置或大小不是數字`
    if (section.width <= 0 || section.height < SECTION_TITLE) return `${name} 放不下標題`
    if (x < -TOLERANCE || y < -TOLERANCE || x + section.width > area.width + TOLERANCE) return `${name} 超出區域`
    if (y + section.height > height + TOLERANCE) return `${name} 超出整體高度`
    const before = sections.slice(0, index)
    if (before.some((other) => other.id === id)) return `${name} 重複`
    const other = before.find((one) => overlaps(section, one))
    if (other) return `${name} 和 ${other.id} 重疊`
    const crossing = placed.find(({ box }) => overlaps(box, section) && !isInSection(box, section))
    if (crossing) return `${crossing.id} 蓋到${name} 的標題或外框`
  }
  return null
}

function noteProblem(area: Size, height: number, note: Note, sections: Section[], placed: { id: string; box: Box }[]): string | null {
  if (!note?.text?.en) return 'note 的 text 至少要有英文 (en)'
  const { x, y } = note
  if (![x, y, note.width, note.height].every(Number.isFinite)) return 'note 的位置或大小不是數字'
  if (note.width <= 0 || note.height <= 0) return 'note 的寬高要大於 0'
  if (x < -TOLERANCE || y < -TOLERANCE || x + note.width > area.width + TOLERANCE) return 'note 超出區域'
  if (y + note.height > height + TOLERANCE) return 'note 超出整體高度'
  const group = placed.find(({ box }) => overlaps(note, box))
  if (group) return `note 和 ${group.id} 重疊`
  const section = sections.find((one) => overlaps(note, one))
  return section ? `note 和區塊 ${section.id} 重疊` : null
}

function padsProblem(area: Size, height: number, pads: Rect, needed: Size | null, others: readonly Rect[]): string | null {
  // 沒有按鈕時不會顯示，放在哪裡都可以
  if (needed === null) return null
  const { x, y } = pads
  if (![x, y, pads.width, pads.height].every(Number.isFinite)) return 'pads 的位置或大小不是數字'
  if (pads.width < Math.min(needed.width, area.width) - TOLERANCE || pads.height < needed.height - TOLERANCE) return 'pads 太小'
  if (x < -TOLERANCE || y < -TOLERANCE || x + pads.width > area.width + TOLERANCE) return 'pads 超出區域'
  if (y + pads.height > height + TOLERANCE) return 'pads 超出整體高度'
  return others.some((other) => overlaps(pads, other)) ? 'pads 和群組、區塊或說明重疊' : null
}

/** 執行排法；結果不正確、拋出錯誤或算太久時會拋出原因。 */
export function runArrange(plugin: LayoutPlugin, input: Input): Result {
  const result = timed(() => plugin.arrange(input))
  const problem = problemOf(input, result)
  if (problem !== null) throw new Error(problem)
  return result
}

/**
 * 量出高度後的結果沿用第一次的寬度與呈現方式，高度才不會因為寬度又改變。
 * 合起來不正確時會拋出原因。
 */
export function settle(plugin: LayoutPlugin, measured: Input, first: Result): Result {
  const result = runArrange(plugin, measured)
  if (Object.keys(result.copies ?? {}).sort().join() !== Object.keys(first.copies ?? {}).sort().join()) throw new Error('量出高度後，copies 不是同一批群組')
  const keep = (boxes: Result['boxes'], before: Result['boxes']) =>
    Object.fromEntries(Object.entries(boxes).map(([id, box]) => [id, { ...box, width: before[id].width, form: before[id].form }]))
  const settled = {
    ...result,
    boxes: keep(result.boxes, first.boxes),
    ...(result.copies && { copies: keep(result.copies, first.copies!) }),
  }
  const problem = problemOf(measured, settled)
  if (problem !== null) throw new Error(problem)
  return settled
}

/** 執行編輯動作；傳回的內容不正確時會拋出原因。 */
export function runChange(plugin: LayoutPlugin, input: Input, action: Action): Change {
  const { data = {}, shared, order, folded } = timed(() => plugin.change!(input, action))
  const ids = input.groups.map(({ id }) => id)
  if (order && (order.length !== ids.length || !ids.every((id) => order.includes(id)))) throw new Error('順序不是同一批群組')
  for (const [id, value] of Object.entries(data)) {
    if (!ids.includes(id)) throw new Error(`沒有 ${id}`)
    checkSaved(id, value, MAX_DATA)
  }
  if (shared !== undefined) checkShared(shared)
  if (folded && !plugin.edit?.toggle) throw new Error('沒有宣告 edit.toggle，不能折疊或展開群組')
  for (const [id, value] of Object.entries(folded ?? {})) {
    if (!ids.includes(id)) throw new Error(`沒有 ${id}`)
    if (typeof value !== 'boolean') throw new Error(`${id} 的 folded 要是 true 或 false`)
  }
  const accepted = Object.entries(folded ?? {}).filter(([id]) => input.groups.find((group) => group.id === id)!.foldable)
  const change = { data, shared, order, folded: accepted.length > 0 ? Object.fromEntries(accepted) : undefined }
  // 沒寫的欄位與 undefined 在存檔後都會不見，先去掉才和重新開啟後相同
  return JSON.parse(JSON.stringify(change)) as Change
}

/** 整個排法共用的內容能不能存檔；不行時拋出原因。 */
export const checkShared = (value: Json) => checkSaved('共用', value, MAX_SHARED)

function checkSaved(name: string, value: Json, limit: number) {
  if (depthOf(value) > MAX_DEPTH) throw new Error(`${name}的內容太多層`)
  if (new TextEncoder().encode(JSON.stringify(value)).length > limit) throw new Error(`${name}的內容超過 ${limit / 1024} KB`)
}

function depthOf(json: Json): number {
  if (json === null || typeof json !== 'object') return 0
  return 1 + Math.max(0, ...Object.values(json).map(depthOf))
}

/** 之後不再執行這個排法，畫面才不會一直停住。 */
export class TooSlow extends Error {}

/** 和畫面用相同的時限；太久時拋出 {@link TooSlow}。 */
export function timed<T>(run: () => T): T {
  const start = performance.now()
  const result = run()
  if (performance.now() - start > MAX_MS) throw new TooSlow('算太久')
  return result
}
