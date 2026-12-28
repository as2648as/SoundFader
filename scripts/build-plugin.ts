// 建置 plugins/ 裡的插件，並組成可以直接載入的資料夾。
// 用法：node scripts/build-plugin.ts demo
// 其餘參數會寫進 plugin.json，成為插件的啟動參數：node scripts/build-plugin.ts matrix --port 50123
import { execFileSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { build, type Rolldown } from 'vite'
import { readVersion } from './version.ts'

const root = path.dirname(import.meta.dirname)
/** 正式版正在執行時檔案不能覆寫，可以用 `CARGO_TARGET_DIR` 建置到別的地方。 */
export const targetDir = path.resolve(root, process.env.CARGO_TARGET_DIR ?? 'target')

interface Manifest {
  version: string
  run?: string[]
  layouts?: string
}

interface Options {
  startArguments?: string[]
  profile?: 'release' | 'debug'
  /** 放插件資料夾的位置。 */
  folder?: string
}

/** 在畫面裡執行的檔案：把同名的 TypeScript 與它用到的程式打包成一個檔案。 */
async function buildModule(source: string, file: string): Promise<string> {
  const entry = path.join(source, file.replace(/\.js$/, '.ts'))
  const [{ output }] = (await build({
    configFile: false,
    logLevel: 'warn',
    build: { write: false, target: 'es2023', lib: { entry, formats: ['es'] } },
  })) as Rolldown.RolldownOutput[]
  if (output.length !== 1) throw new Error(`${file} 應該只有一個檔案，實際有 ${output.length} 個`)
  return output[0].code
}

export async function buildPlugin(name: string, options: Options = {}): Promise<string> {
  const { startArguments = [], profile = 'release', folder = path.join(targetDir, 'plugins') } = options
  const source = path.join(root, 'plugins', name)
  const target = path.join(folder, name)
  const manifest: Manifest = JSON.parse(readFileSync(path.join(source, 'plugin.json'), 'utf8'))
  const { run, layouts } = manifest
  const optimize = profile === 'release' ? ['--release'] : []
  if (run) {
    execFileSync('cargo', ['build', ...optimize, '--locked', '--bin', path.parse(run[0]).name], {
      cwd: root,
      stdio: 'inherit',
    })
  }
  const module = layouts && (await buildModule(source, layouts))

  rmSync(target, { recursive: true, force: true })
  mkdirSync(target, { recursive: true })
  if (run) {
    cpSync(path.join(targetDir, profile, run[0]), path.join(target, run[0]))
    run.push(...startArguments)
  }
  if (module) writeFileSync(path.join(target, layouts), module)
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
