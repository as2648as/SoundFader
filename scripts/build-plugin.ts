// 建置 plugins/ 裡的插件，並組成可以直接載入的資料夾。
// 用法：node scripts/build-plugin.ts demo
// 其餘參數會寫進 plugin.json，成為插件的啟動參數：node scripts/build-plugin.ts matrix --port 50123
import { execFileSync } from 'node:child_process'
import { cpSync, existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import path from 'node:path'

const root = path.dirname(import.meta.dirname)
const [name, ...startArguments] = process.argv.slice(2)
if (!name) throw new Error('請指定 plugins/ 裡的資料夾名稱，例如 demo')

const source = path.join(root, 'plugins', name)
const target = path.join(root, 'target', 'plugins', name)
const manifest: { run: string[] } = JSON.parse(readFileSync(path.join(source, 'plugin.json'), 'utf8'))
const program = manifest.run[0]
if (!program) throw new Error('plugin.json 的 run 不能是空的')

execFileSync('cargo', ['build', '--release', '--locked', '--bin', path.parse(program).name], {
  cwd: root,
  stdio: 'inherit',
})

rmSync(target, { recursive: true, force: true })
mkdirSync(target, { recursive: true })
cpSync(path.join(root, 'target', 'release', program), path.join(target, program))
manifest.run.push(...startArguments)
writeFileSync(path.join(target, 'plugin.json'), `${JSON.stringify(manifest, null, 2)}\n`)
for (const item of ['locales', 'icon.svg']) {
  if (existsSync(path.join(source, item))) {
    cpSync(path.join(source, item), path.join(target, item), { recursive: true })
  }
}
console.log(`插件資料夾：${target}`)
