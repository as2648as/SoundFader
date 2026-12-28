// 開啟開發版：連到假的 Matrix，設定存在 target/dev-data，不會動到使用者的設定與真的 Matrix。
// 可以在這個終端機輸入假 Matrix 的指令，例如 offline。其餘參數會交給 tauri dev。
import { execFileSync, spawn } from 'node:child_process'
import path from 'node:path'
import { createInterface } from 'node:readline'
import { buildPlugin, targetDir } from './build-plugin.ts'

const root = path.dirname(import.meta.dirname)

const folder = path.join(targetDir, 'debug/plugins')
await buildPlugin('matrix', { folder, profile: 'debug' })
await buildPlugin('windows', { folder, profile: 'debug' })
await buildPlugin('layouts', { folder })
await buildPlugin('styles', { folder })
execFileSync('cargo', ['build', '--locked', '-p', 'sf-matrix-sim', '-p', 'sf-mcp'], { cwd: root, stdio: 'inherit' })

const matrix = spawn(path.join(targetDir, 'debug/sf-matrix-sim.exe'), { stdio: ['inherit', 'pipe', 'inherit'] })
const lines = createInterface({ input: matrix.stdout })
const port = await new Promise<string>((resolve, reject) => {
  lines.on('line', (line) => {
    console.log(line)
    const found = /:(\d+)$/.exec(line)
    if (found) resolve(found[1])
  })
  matrix.on('exit', () => reject(new Error('假的 Matrix 沒有啟動')))
})

const app = ['--matrix-port', port, '--data', path.join(root, 'target/dev-data')]
const tauri = spawn(
  process.execPath,
  [path.join(root, 'node_modules/@tauri-apps/cli/tauri.js'), 'dev', ...process.argv.slice(2), '--', '--', ...app],
  { cwd: root, stdio: ['ignore', 'inherit', 'inherit'] },
)
tauri.on('exit', (code) => {
  matrix.kill()
  process.exit(code ?? 1)
})
