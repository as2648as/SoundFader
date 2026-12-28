/** 讓預覽頁使用建置後的內建樣式，和正式版一樣有自己的 Svelte 與樣式表。 */
import path from 'node:path'
import type { Plugin } from 'vite'
import { buildStyles } from './build-plugin.ts'

const ID = 'virtual:basic-styles'
const folder = path.join(path.dirname(import.meta.dirname), 'plugins/styles')

export const basicStyles = (): Plugin => ({
  name: 'soundfader-basic-styles',
  resolveId: (id) => (id === ID ? `\0${ID}` : undefined),
  load(id, options) {
    if (id !== `\0${ID}`) return
    // 單元測試沒有瀏覽器，只用得到名稱、選項與大小
    if (options?.ssr) {
      return `import styles from ${JSON.stringify(path.join(folder, 'styles.ts'))}
export default styles.map(({ component, ...style }) => ({ ...style, mount() { throw new Error('沒有瀏覽器') } }))`
    }
    this.addWatchFile(folder)
    return buildStyles(folder, 'styles.js')
  },
  handleHotUpdate({ file, server }) {
    if (!file.startsWith(folder.replaceAll('\\', '/')) && !file.includes('/ui/style-plugins/')) return
    const module = server.moduleGraph.getModuleById(`\0${ID}`)
    if (!module) return
    server.moduleGraph.invalidateModule(module)
    server.ws.send({ type: 'full-reload' })
    return []
  },
})
