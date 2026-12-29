/** 讀取插件的樣式檔案：先檢查宣告的內容與大小，主程式之後就不必再判斷。 */
import { checkOptions, checkText, CODE, CODE_RULE, fail, isObject } from '../layout-plugins/declared.ts'
import type { Place, Preview, ReadyStyle, Shape, SizeRange, StyleOption } from './api.ts'

const MAX_STYLES = 32
/** 按鈕不小於這個值，整支推桿也不可能更小；太大時一支就佔滿畫面。 */
const [LEAST, MOST] = [20, 1000]

/** 主程式會用到的每一種情況。 */
export const SHAPES: Shape[] = [true, false].flatMap((horizontal) =>
  (['single', 'group', 'folded', ...(horizontal ? ['line'] : [])] as Place[]).flatMap((place) =>
    [true, false].flatMap((master) =>
      [true, false].flatMap((iconOnly) =>
        (place === 'group' ? [null, ...(horizontal ? [46, 110] : [80, 600])] : [null]).map((fixed) => ({ horizontal, place, master, iconOnly, fixed })),
      ),
    ),
  ),
)

const isPair = (value: unknown): value is [number, number] =>
  Array.isArray(value) && value.length === 2 && value.every((one) => Number.isFinite(one) && one >= LEAST && one <= MOST)

function checkSize(where: string, shape: Shape, size: unknown): asserts size is SizeRange {
  const { min, natural } = (isObject(size) ? size : {}) as Partial<SizeRange>
  const name = `${where}的 size (${JSON.stringify(shape)}) `
  if (!isPair(min) || !isPair(natural)) fail(`${name}要寫成 { min: [寬, 高], natural: [寬, 高] }，每個數字在 ${LEAST} 到 ${MOST} 之間`)
  if (natural[0] < min[0] || natural[1] < min[1]) fail(`${name}的 natural 不能比 min 小`)
}

const FLAGS = ['muted', 'soloed', 'disabled', 'idle', 'absent']
const NUMBERS = ['db', 'sound']

function checkPreviewState(where: string, state: unknown) {
  if (!isObject(state)) fail(`${where}要是物件`)
  for (const [name, value] of Object.entries(state)) {
    if (FLAGS.includes(name) ? typeof value !== 'boolean' : !(NUMBERS.includes(name) && Number.isFinite(value))) {
      fail(`${where}的 ${name} 不正確；可以寫 ${FLAGS.join('、')} (true 或 false) 與 ${NUMBERS.join('、')} (數字)`)
    }
  }
}

function checkPreviews(where: string, previews: unknown, options: StyleOption[]) {
  if (!Array.isArray(previews)) fail(`${where}的 previews 要是陣列`)
  for (const preview of previews as unknown[]) {
    if (!isObject(preview) || typeof preview.key !== 'string' || !CODE.test(preview.key)) fail(`${where}的 previews 的 key ${CODE_RULE}`)
    const name = `${where}的預覽 ${preview.key} `
    checkText(`${name}的 name `, preview.name)
    for (const one of ['fader', 'master']) if (preview[one] !== undefined) checkPreviewState(`${name}的 ${one} `, preview[one])
  }
  const keys = new Set((previews as Preview[]).map(({ key }) => key))
  if (keys.size !== previews.length) fail(`${where}的預覽 key 重複`)
  for (const { key, preview } of options) {
    if (preview !== undefined && !keys.has(preview)) fail(`${where}的選項 ${key} 的 preview 沒有宣告在 previews`)
  }
}

function readStyle(plugin: string, value: unknown): ReadyStyle {
  if (!isObject(value)) fail('匯出的陣列裡有不是樣式的內容')
  const { api, id, name, options = [], previews = [], size, mount } = value
  if (typeof id !== 'string' || !CODE.test(id)) fail(`代號「${String(id)}」${CODE_RULE}`)
  const where = `樣式 ${id} `
  if (api !== 1) fail(`${where}的 api 要是 1`)
  checkText(`${where}的 name `, name)
  checkOptions(where, options)
  checkPreviews(where, previews, options)
  if (typeof size !== 'function') fail(`${where}沒有 size`)
  if (typeof mount !== 'function') fail(`${where}沒有 mount，要用 pnpm build:styles 建置`)
  const style = value as unknown as ReadyStyle
  for (const shape of SHAPES) checkSize(where, shape, style.size(shape))
  return {
    // 複製一份，插件之後改自己的物件時，畫面不會跟著變
    ...(JSON.parse(JSON.stringify({ api, name, options, previews })) as ReadyStyle),
    id: `${plugin}/${id}`,
    size: (shape) => style.size(shape),
    mount: (target, props, onerror) => style.mount(target, props, onerror),
  }
}

/**
 * 模組預設匯出的樣式。傳回的 `id` 是「插件識別碼/樣式代號」，不同插件才不會互相影響。
 * 不正確時拋出原因。
 */
export function readStyles(plugin: string, module: unknown): ReadyStyle[] {
  const exported = (module as { default?: unknown } | null)?.default
  if (!Array.isArray(exported)) fail('要用 export default 匯出樣式的陣列')
  if (exported.length > MAX_STYLES) fail(`最多 ${MAX_STYLES} 種樣式`)
  const styles = exported.map((value) => readStyle(plugin, value))
  if (new Set(styles.map(({ id }) => id)).size !== styles.length) fail('樣式的代號重複')
  return styles
}
