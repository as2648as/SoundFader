/** 讀取插件的排法檔案：先檢查宣告的內容，主程式之後就不必再判斷。 */
import type { ActionItem, Edit, Layout, LayoutPlugin } from './api.ts'
import { checkOptions, checkText, CODE, CODE_RULE, fail, isObject } from './declared.ts'
import type { ReadyView } from './view.ts'

const MAX_LAYOUTS = 32

function checkAction(where: string, action: unknown): asserts action is ActionItem {
  if (!isObject(action) || typeof action.key !== 'string' || !CODE.test(action.key)) fail(`${where}的 actions 的 key ${CODE_RULE}`)
  const name = `${where}的動作 ${action.key}`
  checkText(`${name} 的 label `, action.label)
  if (action.scope !== 'group' && action.scope !== 'overview') fail(`${name} 的 scope 要是 group 或 overview`)
  if (action.bar !== undefined && (action.bar !== true || action.scope !== 'overview')) fail(`${name} 的 bar 只能是 true，而且 scope 要是 overview`)
}

/** 兩種排法共同的欄位。 */
function readLayout(plugin: string, value: unknown): Layout {
  if (!isObject(value)) fail('匯出的陣列裡有不是排法的內容')
  const { api, id, name, icon, options = [], actions = [] } = value
  if (typeof id !== 'string' || !CODE.test(id)) fail(`代號「${String(id)}」${CODE_RULE}`)
  const where = `排法 ${id} `
  if (api !== 1) fail(`${where}的 api 要是 1`)
  checkText(`${where}的 name `, name)
  if (typeof icon !== 'string') fail(`${where}的 icon 要是 SVG path`)
  checkOptions(where, options)
  if (!Array.isArray(actions)) fail(`${where}的 actions 要是陣列`)
  for (const action of actions as unknown[]) checkAction(where, action)
  if (new Set((actions as ActionItem[]).map(({ key }) => key)).size !== actions.length) fail(`${where}的動作 key 重複`)
  // 複製一份，插件之後改自己的物件時，畫面不會跟著變
  const declared = JSON.parse(JSON.stringify({ api, name, icon, options, actions })) as Pick<LayoutPlugin, 'api' | 'name' | 'icon' | 'options' | 'actions'>
  if (value.pads !== undefined && value.pads !== 'own') fail(`${where}的 pads 只能是 own`)
  const own = { ...declared, id: `${plugin}/${id}`, ...(value.pads === 'own' && { pads: 'own' as const }) }
  if (value.component !== undefined) fail(`${where}的 component 要先打包成 mount`)
  if (value.mount === undefined) return { ...own, ...readArranged(where, value) }
  if (value.arrange !== undefined) fail(`${where}的 arrange 和 mount 只能有一個`)
  return { ...own, ...readView(where, value) }
}

function readView(where: string, value: Record<string, unknown>): Pick<ReadyView, 'mount' | 'folds' | 'faders'> {
  const { mount, folds, faders } = value
  if (typeof mount !== 'function') fail(`${where}的 mount 要是函式`)
  if (folds !== undefined && folds !== true) fail(`${where}的 folds 只能是 true`)
  if (faders !== undefined && faders !== 'own') fail(`${where}的 faders 只能是 own`)
  const view = value as unknown as ReadyView
  return {
    ...(folds === true && { folds }),
    ...(faders === 'own' && { faders }),
    mount: (target, props, onerror) => view.mount(target, props, onerror),
  }
}

type Arranged = Pick<LayoutPlugin, 'edit' | 'look' | 'select' | 'arrange' | 'change'>

function readArranged(where: string, value: Record<string, unknown>): Arranged {
  const { edit = {}, actions = [], look, select, arrange, change } = value
  if (typeof arrange !== 'function') fail(`${where}沒有 arrange`)
  if (look !== undefined && typeof look !== 'function') fail(`${where}的 look 要是函式`)
  if (select !== undefined && typeof select !== 'function') fail(`${where}的 select 要是函式`)
  if (!isObject(edit)) fail(`${where}的 edit 要是物件`)
  const { move, resize, direction, reset, toggle } = edit as Edit
  if (move !== undefined && move !== 'order' && move !== 'free') fail(`${where}的 edit.move 要是 order 或 free`)
  if ((move === 'free' || resize || direction || reset || toggle) && typeof change !== 'function') fail(`${where}的 edit 需要 change`)
  if ((actions as unknown[]).length > 0 && typeof change !== 'function') fail(`${where}的 actions 需要 change`)
  const layout = value as unknown as LayoutPlugin
  return {
    edit: JSON.parse(JSON.stringify(edit)) as Edit,
    ...(look !== undefined && { look: (options) => layout.look!(options) }),
    ...(select !== undefined && { select: (input) => layout.select!(input) }),
    arrange: (input) => layout.arrange(input),
    ...(typeof change === 'function' && { change: (input, action) => layout.change!(input, action) }),
  }
}

/**
 * 模組預設匯出的排法。傳回的 `id` 是「插件識別碼/排法代號」，不同插件才不會互相影響。
 * 不正確時拋出原因。
 */
export function readLayouts(plugin: string, module: unknown): Layout[] {
  const exported = (module as { default?: unknown } | null)?.default
  if (!Array.isArray(exported)) fail('要用 export default 匯出排法的陣列')
  if (exported.length > MAX_LAYOUTS) fail(`最多 ${MAX_LAYOUTS} 種排法`)
  const layouts = exported.map((value) => readLayout(plugin, value))
  if (new Set(layouts.map(({ id }) => id)).size !== layouts.length) fail('排法的代號重複')
  return layouts
}
