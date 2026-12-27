// 核心不認識 Matrix：核心、控制接口與插件管理員不能出現 Matrix 的名稱、裝置或指令。
import { readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'

const CHECKED_DIRS = ['crates/sf-core', 'crates/sf-api', 'crates/sf-host']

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

function main() {
  const root = path.dirname(import.meta.dirname)
  const problems: string[] = []
  let fileCount = 0

  for (const dir of CHECKED_DIRS) {
    for (const entry of readdirSync(path.join(root, dir), { recursive: true, withFileTypes: true })) {
      if (!entry.isFile()) continue
      fileCount++
      const file = path.join(entry.parentPath, entry.name)
      const shown = path.relative(root, file).replaceAll('\\', '/')
      if (MATRIX_NAMES.test(shown)) problems.push(`${shown}：檔案名稱`)
      for (const { line, text } of findMatrixNames(readFileSync(file, 'utf8'))) {
        problems.push(`${shown}:${line}：${text}`)
      }
    }
  }

  if (problems.length > 0) {
    console.error(`核心出現 Matrix 專用名稱，請移到 Matrix 插件：\n  ${problems.join('\n  ')}`)
    process.exitCode = 1
  } else {
    console.log(`核心名稱檢查通過 (${fileCount} 個檔案)`)
  }
}

if (import.meta.main) main()
