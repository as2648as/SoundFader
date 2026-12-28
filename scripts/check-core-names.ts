// 核心與介面不認識 Matrix：核心、控制接口、插件管理員與介面不能出現 Matrix 的名稱、裝置或指令。
import { readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'

const CHECKED_DIRS = ['crates/sf-core', 'crates/sf-api', 'crates/sf-host', 'crates/sf-pipe', 'connectors/mcp', 'ui']

/** 假資料模擬接上 Matrix 的畫面，不會放進成品。 */
const EXCLUDED_DIRS = ['ui/state/fake']

const MATRIX_NAMES = /matrix|vb-?audio|vban|vaio|\b6980\b|\bslot\([^)]*\)\.|\.(?:in|out)\[|dbgain/i

export interface Finding {
  line: number
  text: string
}

export function findMatrixNames(source: string): Finding[] {
  return source
    .split(/\r?\n/)
    .map((text, index) => ({ line: index + 1, text: text.trim() }))
    .filter(({ text }) => MATRIX_NAMES.test(text))
}

/** `file` 是相對於 repo 根目錄、以斜線分隔的路徑。 */
export const isChecked = (file: string) => !EXCLUDED_DIRS.some((dir) => file.startsWith(`${dir}/`))

function main() {
  const root = path.dirname(import.meta.dirname)
  const problems: string[] = []
  let fileCount = 0

  for (const dir of CHECKED_DIRS) {
    for (const entry of readdirSync(path.join(root, dir), { recursive: true, withFileTypes: true })) {
      if (!entry.isFile()) continue
      const file = path.join(entry.parentPath, entry.name)
      const shown = path.relative(root, file).replaceAll('\\', '/')
      if (!isChecked(shown)) continue
      fileCount++
      if (MATRIX_NAMES.test(shown)) problems.push(`${shown}：檔案名稱`)
      for (const { line, text } of findMatrixNames(readFileSync(file, 'utf8'))) {
        problems.push(`${shown}:${line}：${text}`)
      }
    }
  }

  if (problems.length > 0) {
    console.error(`核心或介面出現 Matrix 專用名稱，請移到 Matrix 插件：\n  ${problems.join('\n  ')}`)
    process.exitCode = 1
  } else {
    console.log(`核心名稱檢查通過 (${fileCount} 個檔案)`)
  }
}

if (import.meta.main) main()
