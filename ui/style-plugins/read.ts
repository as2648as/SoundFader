/** 讀取插件的樣式檔案：先檢查宣告的內容與大小，主程式之後就不必再判斷。 */
import { checkText, CODE, CODE_RULE, fail, isObject, readItems, readOptions } from '../layout-plugins/declared.ts'
import type { CompactForm, FullForm, FullPlace, Preview, Ready, ReadyStyle, Shape, SizeRange, StyleOption } from './api.ts'

/** 按鈕不小於這個值，整支推桿也不可能更小；太大時一支就佔滿畫面。 */
const [LEAST, MOST] = [20, 1000]

/** 排法一定會留給精簡形式的空間：[寬, 高]。 */
const COMPACT_ROOM = [64, 28]

/** 主程式會用到的每一種情況。 */
export const SHAPES: Shape[] = [true, false].flatMap((horizontal) =>
  (['single', 'group', 'folded', ...(horizontal ? ['line'] : [])] as FullPlace[]).flatMap((place) =>
    [true, false].flatMap((master) =>
      [true, false].flatMap((iconOnly) =>
        (place === 'group' ? [null, ...(horizontal ? [46, 110] : [80, 600])] : [null]).map((fixed) => ({
          horizontal,
          place,
          master,
          iconOnly,
          fixed,
          titleWidth: horizontal ? 70 : 0,
          soloSpace: true,
        })),
      ),
    ),
  ),
)

const isPair = (value: unknown): value is [number, number] =>
  Array.isArray(value) && value.length === 2 && value.every((one) => Number.isFinite(one) && one >= LEAST && one <= MOST)

function checkSize(name: string, size: unknown): asserts size is SizeRange {
  const { min, natural } = (isObject(size) ? size : {}) as Partial<SizeRange>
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
  for (const { id, preview } of options) {
    if (preview !== undefined && !keys.has(preview)) fail(`${where}的選項 ${id} 的 preview 沒有宣告在 previews`)
  }
}

type Mount = Ready<FullForm>['mount']

function readMount(where: string, form: unknown): Mount {
  if (!isObject(form)) fail(`${where}要是物件`)
  if (typeof form.mount !== 'function') fail(`${where}沒有 mount，要用 pnpm build:styles 建置`)
  const { mount } = form as unknown as { mount: Mount }
  return (target, props, onerror) => mount.call(form, target, props, onerror)
}

function readFull(style: string, form: unknown): Ready<FullForm> {
  const where = `${style}的完整形式 (full) `
  const mount = readMount(where, form)
  const { size } = form as FullForm
  if (typeof size !== 'function') fail(`${where}沒有 size`)
  const sizeOf = (shape: Shape) => size.call(form, shape)
  for (const shape of SHAPES) checkSize(`${where}的 size (${JSON.stringify(shape)}) `, sizeOf(shape))
  return { size: sizeOf, mount }
}

function readCompact(style: string, form: unknown): Ready<CompactForm> {
  const where = `${style}的精簡形式 (compact) `
  const mount = readMount(where, form)
  const { size } = form as CompactForm
  checkSize(`${where}的 size `, size)
  if (size.min.some((one, side) => one > COMPACT_ROOM[side])) fail(`${where}的 min 不能超過 ${COMPACT_ROOM.join(' x ')}`)
  return { size: { min: [...size.min], natural: [...size.natural] }, mount }
}

function readStyle(plugin: string, value: unknown): ReadyStyle {
  if (!isObject(value)) fail('匯出的陣列裡有不是樣式的內容')
  const { api, id, name, icon, options = [], previews = [], solo, full, compact } = value
  if (typeof id !== 'string' || !CODE.test(id)) fail(`代號「${String(id)}」${CODE_RULE}`)
  const where = `樣式 ${id} `
  if (api !== 1) fail(`${where}的 api 要是 1`)
  checkText(`${where}的 name `, name)
  if (icon !== undefined && typeof icon !== 'string') fail(`${where}的 icon 要是 SVG path`)
  const own = readOptions<StyleOption>(plugin, where, options)
  checkPreviews(where, previews, own)
  if (solo !== 'button' && solo !== 'none') fail(`${where}要用 solo 說明獨奏：'button' (有按鈕) 或 'none' (不支援)`)
  if (full === undefined && compact === undefined) fail(`${where}要提供 full (完整) 或 compact (精簡)，至少一種`)
  return {
    // 複製一份，插件之後改自己的物件時，畫面不會跟著變
    ...(JSON.parse(JSON.stringify({ api, name, icon, previews, solo })) as ReadyStyle),
    options: own,
    id: `${plugin}/${id}`,
    ...(full !== undefined && { full: readFull(where, full) }),
    ...(compact !== undefined && { compact: readCompact(where, compact) }),
  }
}

/**
 * 模組預設匯出的樣式。傳回的 `id` 是「插件識別碼/樣式代號」，不同插件才不會互相影響。
 * 不正確時拋出原因。
 */
export const readStyles = (plugin: string, module: unknown): ReadyStyle[] => readItems('樣式', module, (value) => readStyle(plugin, value))
