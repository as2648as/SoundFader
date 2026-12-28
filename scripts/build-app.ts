// 建置正式版：主程式、給 AI 工具啟動的 soundfader-mcp.exe，以及放在旁邊的兩個內建插件。完成後直接執行 target/release/SoundFader.exe。
// 設定 CARGO_TARGET_DIR 時，改放到那個資料夾的 release/。
import { execFileSync } from 'node:child_process'
import path from 'node:path'
import { buildPlugin, targetDir } from './build-plugin.ts'

const root = path.dirname(import.meta.dirname)

execFileSync(process.execPath, [path.join(root, 'node_modules/@tauri-apps/cli/tauri.js'), 'build'], {
  cwd: root,
  stdio: 'inherit',
})
execFileSync('cargo', ['build', '--release', '--locked', '--bin', 'soundfader-mcp'], { cwd: root, stdio: 'inherit' })

const folder = path.join(targetDir, 'release/plugins')
// 正式版才連到真的 Matrix；測試時用主程式的 --matrix-port 取代這個參數
buildPlugin('matrix', { folder, startArguments: ['--real'] })
buildPlugin('windows', { folder })
console.log(`完成：${path.join(targetDir, 'release/SoundFader.exe')}`)
