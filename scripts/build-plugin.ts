// 建置 plugins/ 裡的插件，並組成可以直接載入的資料夾。
// 用法：node scripts/build-plugin.ts demo
// 其餘參數會寫進 plugin.json，成為插件的啟動參數：node scripts/build-plugin.ts matrix --port 50123
import { execFileSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { readVersion } from './version.ts'

const root = path.dirname(import.meta.dirname)
/** 正式版正在執行時檔案不能覆寫，可以用 `CARGO_TARGET_DIR` 建置到別的地方。 */
export const targetDir = path.resolve(root, process.env.CARGO_TARGET_DIR ?? 'target')

interface Options {
  startArguments?: string[]
  profile?: 'release' | 'debug'
  /** 放插件資料夾的位置。 */
  folder?: string
}

export function buildPlugin(name: string, options: Options = {}): string {
  const { startArguments = [], profile = 'release', folder = path.join(targetDir, 'plugins') } = options
  const source = path.join(root, 'plugins', name)
  const target = path.join(folder, name)
  const manifest: { version: string; run: string[] } = JSON.parse(readFileSync(path.join(source, 'plugin.json'), 'utf8'))
  const program = manifest.run[0]
  if (!program) throw new Error('plugin.json 的 run 不能是空的')

  const optimize = profile === 'release' ? ['--release'] : []
  execFileSync('cargo', ['build', ...optimize, '--locked', '--bin', path.parse(program).name], {
    cwd: root,
    stdio: 'inherit',
  })

  rmSync(target, { recursive: true, force: true })
  mkdirSync(target, { recursive: true })
  cpSync(path.join(targetDir, profile, program), path.join(target, program))
  manifest.version = readVersion()
  manifest.run.push(...startArguments)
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
  console.log(`插件資料夾：${buildPlugin(name, { startArguments })}`)
}
