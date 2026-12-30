/** 讓預覽頁使用建置後的內建排法與樣式，和正式版一樣有自己的 Svelte 與樣式表。 */
import path from 'node:path'
import type { Plugin } from 'vite'
import { buildLayouts, buildStyles } from './build-plugin.ts'

const plugins = path.join(path.dirname(import.meta.dirname), 'plugins')

const MODULES = [
  { id: 'virtual:basic-layouts', folder: path.join(plugins, 'layouts'), file: 'layouts', build: buildLayouts, shared: '/ui/layout-plugins/' },
  { id: 'virtual:basic-styles', folder: path.join(plugins, 'styles'), file: 'styles', build: buildStyles, shared: '/ui/style-plugins/' },
]

export const basicModules = (): Plugin => ({
  name: 'soundfader-basic-modules',
  resolveId: (id) => (MODULES.some((module) => module.id === id) ? `\0${id}` : undefined),
  load(id, options) {
    const module = MODULES.find((one) => id === `\0${one.id}`)
    if (!module) return
    const { folder, file, build } = module
    // 單元測試沒有瀏覽器，只用得到元件以外的內容
    if (options?.ssr) {
      return `import items from ${JSON.stringify(path.join(folder, `${file}.ts`))}
const mount = () => { throw new Error('沒有瀏覽器') }
const ready = ({ component, ...item }) => component ? { ...item, mount } : item
export default items.map(({ full, compact, ...item }) => ({ ...ready(item), ...(full && { full: ready(full) }), ...(compact && { compact: ready(compact) }) }))`
    }
    this.addWatchFile(folder)
    return build(folder, `${file}.js`)
  },
  handleHotUpdate({ file, server }) {
    const changed = MODULES.filter(({ folder, shared }) => file.startsWith(folder.replaceAll('\\', '/')) || file.includes(shared))
      .map(({ id }) => server.moduleGraph.getModuleById(`\0${id}`))
      .filter((module) => module !== undefined)
    if (changed.length === 0) return
    for (const module of changed) server.moduleGraph.invalidateModule(module)
    server.ws.send({ type: 'full-reload' })
    return []
  },
})
