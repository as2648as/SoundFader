/** 讀取插件的排法檔案：先檢查宣告的內容，主程式之後就不必再判斷。 */
import type { ActionItem, Edit, LayoutPlugin } from './api.ts'
import { checkOptions, checkText, CODE, CODE_RULE, fail, isObject } from './declared.ts'

const MAX_LAYOUTS = 32

function checkAction(where: string, action: unknown): asserts action is ActionItem {
  if (!isObject(action) || typeof action.key !== 'string' || !CODE.test(action.key)) fail(`${where}的 actions 的 key ${CODE_RULE}`)
  const name = `${where}的動作 ${action.key}`
  checkText(`${name} 的 label `, action.label)
  if (action.scope !== 'group' && action.scope !== 'overview') fail(`${name} 的 scope 要是 group 或 overview`)
}

function readLayout(plugin: string, value: unknown): LayoutPlugin {
  if (!isObject(value)) fail('匯出的陣列裡有不是排法的內容')
  const { api, id, name, icon, options = [], edit = {}, actions = [], usesFaderHeight, select, arrange, change } = value
  if (typeof id !== 'string' || !CODE.test(id)) fail(`代號「${String(id)}」${CODE_RULE}`)
  const where = `排法 ${id} `
  if (api !== 1) fail(`${where}的 api 要是 1`)
  checkText(`${where}的 name `, name)
  if (typeof icon !== 'string') fail(`${where}的 icon 要是 SVG path`)
  if (typeof usesFaderHeight !== 'boolean') fail(`${where}的 usesFaderHeight 要是 true 或 false`)
  checkOptions(where, options)
  if (typeof arrange !== 'function') fail(`${where}沒有 arrange`)
  if (select !== undefined && typeof select !== 'function') fail(`${where}的 select 要是函式`)
  if (!isObject(edit)) fail(`${where}的 edit 要是物件`)
  const { move, resize, direction, reset, toggle } = edit as Edit
  if (move !== undefined && move !== 'order' && move !== 'free') fail(`${where}的 edit.move 要是 order 或 free`)
  if ((move === 'free' || resize || direction || reset || toggle) && typeof change !== 'function') fail(`${where}的 edit 需要 change`)
  if (!Array.isArray(actions)) fail(`${where}的 actions 要是陣列`)
  for (const action of actions as unknown[]) checkAction(where, action)
  if (new Set((actions as ActionItem[]).map(({ key }) => key)).size !== actions.length) fail(`${where}的動作 key 重複`)
  if (actions.length > 0 && typeof change !== 'function') fail(`${where}的 actions 需要 change`)
  const layout = value as unknown as LayoutPlugin
  return {
    // 複製一份，插件之後改自己的物件時，畫面不會跟著變
    ...(JSON.parse(JSON.stringify({ api, name, icon, options, edit, actions, usesFaderHeight })) as LayoutPlugin),
    id: `${plugin}/${id}`,
    ...(select !== undefined && { select: (input) => layout.select!(input) }),
    arrange: (input) => layout.arrange(input),
    ...(typeof change === 'function' && { change: (input, action) => layout.change!(input, action) }),
  }
}

/**
 * 模組預設匯出的排法。傳回的 `id` 是「插件識別碼/排法代號」，不同插件才不會互相影響。
 * 不正確時拋出原因。
 */
export function readLayouts(plugin: string, module: unknown): LayoutPlugin[] {
  const exported = (module as { default?: unknown } | null)?.default
  if (!Array.isArray(exported)) fail('要用 export default 匯出排法的陣列')
  if (exported.length > MAX_LAYOUTS) fail(`最多 ${MAX_LAYOUTS} 種排法`)
  const layouts = exported.map((value) => readLayout(plugin, value))
  if (new Set(layouts.map(({ id }) => id)).size !== layouts.length) fail('排法的代號重複')
  return layouts
}
