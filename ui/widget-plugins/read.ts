/** 讀取插件的小工具檔案：先檢查宣告的內容，主程式之後就不必再判斷。 */
import { checkText, CODE, CODE_RULE, fail, isObject, readItems, readOptions } from '../layout-plugins/declared.ts'
import type { Widget } from './api.ts'

function readWidget(plugin: string, value: unknown): Widget {
  if (!isObject(value)) fail('匯出的陣列裡有不是小工具的內容')
  const { api, id, name, options = [], hidden = false, mount } = value
  if (typeof id !== 'string' || !CODE.test(id)) fail(`代號「${String(id)}」${CODE_RULE}`)
  const where = `小工具 ${id} `
  if (api !== 1) fail(`${where}的 api 要是 1`)
  checkText(`${where}的 name `, name)
  const own = readOptions(plugin, where, options)
  if (typeof hidden !== 'boolean') fail(`${where}的 hidden 要是 true 或 false`)
  if (typeof mount !== 'function') fail(`${where}的 mount 要是函式`)
  const widget = value as unknown as Widget
  return {
    // 複製一份，插件之後改自己的物件時，畫面不會跟著變
    ...(JSON.parse(JSON.stringify({ api, name, hidden })) as Widget),
    options: own,
    id: `${plugin}/${id}`,
    mount: (target, props, onerror) => widget.mount(target, props, onerror),
  }
}

/** 模組預設匯出的小工具。傳回的 `id` 是「插件識別碼/小工具代號」。不正確時拋出原因。 */
export const readWidgets = (plugin: string, module: unknown): Widget[] => readItems('小工具', module, (value) => readWidget(plugin, value))
