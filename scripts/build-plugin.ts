// 建置 plugins/ 裡的插件，並組成可以直接載入的資料夾。
// 用法：node scripts/build-plugin.ts demo
// 其餘參數會寫進 plugin.json，成為插件的啟動參數：node scripts/build-plugin.ts matrix --port 50123
import { execFileSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { svelte } from '@sveltejs/vite-plugin-svelte'
import { build, type Plugin, type Rolldown } from 'vite'
import { readVersion } from './version.ts'

const root = path.dirname(import.meta.dirname)
/** 正式版正在執行時檔案不能覆寫，可以用 `CARGO_TARGET_DIR` 建置到別的地方。 */
export const targetDir = path.resolve(root, process.env.CARGO_TARGET_DIR ?? 'target')

interface Manifest {
  version: string
  run?: string[]
  layouts?: string
  styles?: string
  widgets?: string
}

interface Options {
  startArguments?: string[]
  profile?: 'release' | 'debug'
  /** 放插件資料夾的位置。 */
  folder?: string
}

/** 在畫面裡執行的檔案：把 `entry` 與它用到的程式打包成一個檔案。 */
async function bundle(entry: string, plugins: Plugin[][] = []) {
  const [{ output }] = (await build({
    root,
    configFile: false,
    logLevel: 'warn',
    plugins,
    // 插件資料夾不一定在這個 repo 裡，一律使用這裡的 Svelte
    resolve: { dedupe: ['svelte'] },
    build: { write: false, target: 'es2023', lib: { entry, formats: ['es'], cssFileName: 'styles' } },
  })) as Rolldown.RolldownOutput[]
  const [code, ...others] = output.filter((file) => file.type === 'chunk').map((file) => file.code)
  if (others.length > 0) throw new Error(`${path.basename(entry)} 應該打包成一個檔案，實際有 ${others.length + 1} 個`)
  const css = output.flatMap((file) => (file.type === 'asset' && file.fileName.endsWith('.css') ? [String(file.source)] : []))
  const files = output.flatMap((file) => (file.type === 'chunk' ? Object.keys(file.modules) : []))
  return { code, css: css.join('\n'), files }
}

const sourceOf = (source: string, file: string) => path.join(source, file.replace(/\.js$/, '.ts'))

/** 打包後換成 CSS 的內容。 */
const CSS_PLACE = '__SOUNDFADER_CSS__'

/** 把用 Svelte 寫的匯出內容包成主程式使用的樣子。 */
interface Wrapper {
  /** 包裝的程式與它匯出的函式。 */
  file: string
  name: string
}

/**
 * 元件連同它的 Svelte 包成 `mount`，元件的 CSS 改用 adoptedStyleSheets 加入。
 * 主程式的內容安全政策會擋下執行時加入的 `<style>`。
 */
async function bundleSvelte(entry: string, { file, name }: Wrapper): Promise<string> {
  const wrapper: Plugin = {
    name: 'soundfader-components',
    enforce: 'pre',
    // 從原本的檔案進入時換成包好的樣子；包好的裡面再匯入一次，才是真正的內容
    load: (id) =>
      path.normalize(id) === path.normalize(entry)
        ? `import items from ${JSON.stringify(`${entry}?source`)}
import { ${name} } from ${JSON.stringify(path.join(root, file))}
export default Array.isArray(items) ? ${name}(items, '${CSS_PLACE}') : items`
        : null,
  }
  const { code, css } = await bundle(entry, [[wrapper], svelte({ configFile: false }) as Plugin[]])
  const place = new RegExp(`(["'\`])${CSS_PLACE}\\1`)
  if (!place.test(code)) throw new Error('沒有地方可以放 CSS')
  return code.replace(place, () => JSON.stringify(css))
}

export const buildStyles = (source: string, file: string) =>
  bundleSvelte(sourceOf(source, file), { file: 'ui/style-plugins/ready.svelte.ts', name: 'readyStyles' })

/** 沒有用到 Svelte 元件的排法直接打包，不必帶著 Svelte。 */
export async function buildLayouts(source: string, file: string): Promise<string> {
  const entry = sourceOf(source, file)
  const { code, files } = await bundle(entry, [svelte({ configFile: false }) as Plugin[]])
  if (!files.some((one) => one.endsWith('.svelte'))) return code
  return bundleSvelte(entry, { file: 'ui/layout-plugins/ready.svelte.ts', name: 'readyLayouts' })
}

/** 小工具不使用 Svelte 元件，只要打包成一個檔案。 */
export const buildWidgets = async (source: string, file: string) => (await bundle(sourceOf(source, file))).code

const MODULES = { layouts: buildLayouts, styles: buildStyles, widgets: buildWidgets }

export async function buildPlugin(name: string, options: Options = {}): Promise<string> {
  const { startArguments = [], profile = 'release', folder = path.join(targetDir, 'plugins') } = options
  const source = path.join(root, 'plugins', name)
  const target = path.join(folder, name)
  const manifest: Manifest = JSON.parse(readFileSync(path.join(source, 'plugin.json'), 'utf8'))
  const { run } = manifest
  const optimize = profile === 'release' ? ['--release'] : []
  if (run) {
    execFileSync('cargo', ['build', ...optimize, '--locked', '--bin', path.parse(run[0]).name], {
      cwd: root,
      stdio: 'inherit',
    })
  }
  const modules: [file: string, code: string][] = []
  for (const [ability, buildModule] of Object.entries(MODULES)) {
    const file = manifest[ability as keyof typeof MODULES]
    if (file) modules.push([file, await buildModule(source, file)])
  }

  rmSync(target, { recursive: true, force: true })
  mkdirSync(target, { recursive: true })
  if (run) {
    cpSync(path.join(targetDir, profile, run[0]), path.join(target, run[0]))
    run.push(...startArguments)
  }
  for (const [file, code] of modules) writeFileSync(path.join(target, file), code)
  manifest.version = readVersion()
  writeFileSync(path.join(target, 'plugin.json'), `${JSON.stringify(manifest, null, 2)}\n`)
  for (const item of ['locales', 'icon.svg']) {
    if (existsSync(path.join(source, item))) {
      cpSync(path.join(source, item), path.join(target, item), { recursive: true })
    }
  }
  return target
}

if (import.meta.main) {
  const [name, ...startArguments] = process.argv.slice(2)
  if (!name) throw new Error('請指定 plugins/ 裡的資料夾名稱，例如 demo')
  console.log(`插件資料夾：${await buildPlugin(name, { startArguments })}`)
}
