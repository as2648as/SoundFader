import { execFileSync } from 'node:child_process'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { expect, test } from 'vitest'
import { checkLayouts } from './check-plugin.ts'
import type { Finding } from './check-styles.ts'

const root = path.dirname(import.meta.dirname)

const layout = (arrange: string, before = '') => `${before}
export default [{ api: 1, id: 'a', name: { en: 'A' }, icon: '', usesFaderHeight: false, arrange(input) { ${arrange} } }]`

const problemsOf = (findings: Finding[]) => findings.flatMap(({ problems }) => problems)

/** 文件裡的 JavaScript 範例；放在步驟裡的有縮排。 */
const examplesIn = (file: string) =>
  [...readFileSync(path.join(root, 'docs', file), 'utf8').matchAll(/^ *```js\r?\n([\s\S]*?)^ *```/gm)].map(([, code]) => code)

// 自由移動的範例動作很多，電腦忙碌時會比較久
for (const [file, limit] of [['layout-plugins.md', 5_000], ['layout-plugins-free.md', 30_000]] as const) {
  test(`文件 ${file} 的第一個範例_直接存成檔案就通過檢查`, async () => {
    const findings = await checkLayouts('com.example.my-layouts', examplesIn(file)[0])
    expect(problemsOf(findings)).toEqual([])
    expect(findings.length).toBeGreaterThan(1)
  }, limit)
}

test('文件的測試範例_和自由移動的範例放在一起就能通過', () => {
  const dir = mkdtempSync(path.join(tmpdir(), 'soundfader-docs-'))
  try {
    const [layouts, , own] = examplesIn('layout-plugins-free.md')
    writeFileSync(path.join(dir, 'package.json'), '{ "type": "module" }')
    writeFileSync(path.join(dir, 'layouts.js'), layouts)
    writeFileSync(path.join(dir, 'layouts.test.mjs'), own)
    // 沒有通過時會拋出，並附上原因
    execFileSync(process.execPath, ['--test'], { cwd: dir, encoding: 'utf8' })
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test.each([
  ['排列時不會結束', layout('for (;;);'), '無窮迴圈'],
  ['載入時不會結束', layout('', 'for (;;);'), '無窮迴圈'],
  ['結果少了群組', layout('return { height: 0, boxes: {} }'), '群組的數量不對'],
  ['沒有打包成一個檔案', `import { a } from './a.js'\n${layout('return a(input)')}`, './a.js'],
  ['匯出的內容不對', 'export const layouts = []', 'export default'],
  ['語法錯誤', 'export default [', 'Error'],
])('%s_停下並說明原因', async (_, code, reason) => {
  const findings = await checkLayouts('com.example.my-layouts', code, 300)
  expect(problemsOf(findings).join('\n')).toContain(reason)
})
