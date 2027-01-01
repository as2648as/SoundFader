/** 檢查插件宣告的文字與選項；排法、樣式與小工具共用。不正確時拋出原因。 */
import type { Option, Text } from './api.ts'

export const CODE = /^[a-z0-9-]{1,32}$/
export const CODE_RULE = '只能用小寫英數與連字號，最多 32 個字'

export function fail(reason: string): never {
  throw new Error(reason)
}

export const isObject = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value)

export function checkText(where: string, text: unknown): asserts text is Text {
  if (!isObject(text) || !Object.values(text).every((value) => typeof value === 'string')) fail(`${where}要寫成 { en: '…' }`)
  if (!text.en) fail(`${where}至少要有英文 (en)`)
}

/** 選項的文字可以直接寫、寫各種語言，或寫語言檔的代號。 */
function checkWords(where: string, words: unknown) {
  if (typeof words === 'string' ? words !== '' : isObject(words) && typeof words.key === 'string' && words.key !== '') return
  if (typeof words === 'string') fail(`${where}不能是空的`)
  checkText(where, words)
}

const isValue = (value: unknown) => ['string', 'boolean'].includes(typeof value) || Number.isFinite(value)

/** 和核心的預設相同。 */
const MAX_LENGTH = 1000

function checkOption(where: string, option: unknown): asserts option is Option {
  if (!isObject(option) || typeof option.id !== 'string' || option.id === '') fail(`${where}的選項沒有 id`)
  const name = `${where}的選項 ${option.id}`
  checkWords(`${name} 的 name `, option.name)
  if (option.note !== undefined) checkWords(`${name} 的 note `, option.note)
  if (option.bar !== undefined && option.bar !== true && option.bar !== 'edit') fail(`${name} 的 bar 只能是 true 或 edit`)
  if (option.bar !== undefined && option.type === 'text') fail(`${name} 是文字，不能寫 bar`)
  if (option.hidden !== undefined && option.hidden !== true) fail(`${name} 的 hidden 只能是 true`)
  if (option.when !== undefined && !(isObject(option.when) && Object.values(option.when).every(isValue))) fail(`${name} 的 when 要寫成 { 選項: 值 }`)
  if (option.type === 'switch') {
    if (typeof option.default !== 'boolean') fail(`${name} 的 default 要是 true 或 false`)
  } else if (option.type === 'text') {
    const { maxLength = MAX_LENGTH, default: value } = option
    if (!Number.isInteger(maxLength) || (maxLength as number) < 1) fail(`${name} 的 maxLength 要是大於 0 的整數`)
    if (typeof value !== 'string' || [...value].length > (maxLength as number)) fail(`${name} 的 default 要是文字，而且不超過 maxLength`)
  } else if (option.type === 'number') {
    const { min, max, step = 1, auto, unit, measure, default: value } = option
    if (auto !== undefined) checkWords(`${name} 的 auto `, auto)
    if (unit !== undefined) checkWords(`${name} 的 unit `, unit)
    if (measure !== undefined && measure !== 'faderHeight' && measure !== 'faderWidth') fail(`${name} 的 measure 只能是 faderHeight 或 faderWidth`)
    const numbers = [min, max, step, auto !== undefined && value === 'auto' ? min : value] as number[]
    if (!numbers.every(Number.isFinite)) fail(`${name} 要有 min、max 與 default`)
    const [low, high, by, usual] = numbers
    if (low >= high || by <= 0 || usual < low || usual > high) fail(`${name} 的 default 不在 min 到 max 之間，或 step 不大於 0`)
  } else if (option.type === 'choice') {
    const items: unknown = option.items
    if (!Array.isArray(items) || items.length === 0) fail(`${name} 沒有 items`)
    for (const item of items as Record<string, unknown>[]) {
      if (!isObject(item) || typeof item.id !== 'string') fail(`${name} 的 items 要寫成 { id, name }`)
      checkWords(`${name} 的 ${item.id} `, item.name)
      if (item.note !== undefined) checkWords(`${name} 的 ${item.id} 的 note `, item.note)
      if (item.icon !== undefined && typeof item.icon !== 'string') fail(`${name} 的 ${item.id} 的 icon 要是 SVG path`)
    }
    if (!items.some(({ id }) => id === option.default)) fail(`${name} 的 default 不在 items 裡`)
  } else fail(`${name} 的 type 要是 choice、switch、number 或 text`)
}

/** 檢查並複製一份，插件之後改自己的物件時，畫面不會跟著變。語言檔的代號補上是哪個插件的。 */
export function readOptions<One extends Option>(plugin: string, where: string, options: unknown): One[] {
  if (!Array.isArray(options)) fail(`${where}的 options 要是陣列`)
  for (const option of options as unknown[]) checkOption(where, option)
  const ids = new Set((options as Option[]).map(({ id }) => id))
  if (ids.size !== options.length) fail(`${where}的選項 id 重複`)
  for (const { id, when = {} } of options as Option[]) {
    const unknown = Object.keys(when).find((other) => other === id || !ids.has(other))
    if (unknown !== undefined) fail(`${where}的選項 ${id} 的 when 沒有選項 ${unknown}`)
  }
  return JSON.parse(JSON.stringify(options), (name, value: unknown) =>
    name !== 'when' && isObject(value) && typeof value.key === 'string' ? { ...value, plugin } : value,
  ) as One[]
}

/** 一個插件最多提供多少種。 */
const MAX_ITEMS = 32

/** 逐一讀取模組預設匯出的陣列。`noun` 是裡面的東西叫什麼。 */
export function readItems<Item extends { id: string }>(noun: string, module: unknown, read: (value: unknown) => Item): Item[] {
  const exported = (module as { default?: unknown } | null)?.default
  if (!Array.isArray(exported)) fail(`要用 export default 匯出${noun}的陣列`)
  if (exported.length > MAX_ITEMS) fail(`最多 ${MAX_ITEMS} 種${noun}`)
  const items = exported.map(read)
  if (new Set(items.map(({ id }) => id)).size !== items.length) fail(`${noun}的代號重複`)
  return items
}
