/** 檢查插件宣告的文字與選項；排法與樣式共用。不正確時拋出原因。 */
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

function checkOption(where: string, option: unknown): asserts option is Option {
  if (!isObject(option) || typeof option.key !== 'string' || option.key === '') fail(`${where}的選項沒有 key`)
  const name = `${where}的選項 ${option.key}`
  checkText(`${name} 的 label `, option.label)
  if (option.type === 'toggle') {
    if (typeof option.default !== 'boolean') fail(`${name} 的 default 要是 true 或 false`)
  } else if (option.type === 'number') {
    const { min, max, step, default: value } = option
    const numbers = [min, max, step, value] as number[]
    if (!numbers.every(Number.isFinite)) fail(`${name} 要有 min、max、step 與 default`)
    const [low, high, by, usual] = numbers
    if (low >= high || by <= 0 || usual < low || usual > high) fail(`${name} 的 default 不在 min 到 max 之間，或 step 不大於 0`)
  } else if (option.type === 'choice') {
    const choices: unknown = option.choices
    if (!Array.isArray(choices) || choices.length === 0) fail(`${name} 沒有 choices`)
    for (const choice of choices as Record<string, unknown>[]) {
      if (!isObject(choice) || typeof choice.value !== 'string') fail(`${name} 的 choices 要寫成 { value, label }`)
      checkText(`${name} 的 ${choice.value} `, choice.label)
      if (choice.note !== undefined) checkText(`${name} 的 ${choice.value} 的 note `, choice.note)
    }
    if (!choices.some(({ value }) => value === option.default)) fail(`${name} 的 default 不在 choices 裡`)
  } else fail(`${name} 的 type 要是 choice、toggle 或 number`)
}

export function checkOptions(where: string, options: unknown): asserts options is Option[] {
  if (!Array.isArray(options)) fail(`${where}的 options 要是陣列`)
  for (const option of options as unknown[]) checkOption(where, option)
  if (new Set((options as Option[]).map(({ key }) => key)).size !== options.length) fail(`${where}的選項 key 重複`)
}
