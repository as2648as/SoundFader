import { readFileSync } from 'node:fs'
import path from 'node:path'
import { expect, test } from 'vitest'
import { checkLayouts, type Finding } from './check-plugin.ts'

const root = path.dirname(import.meta.dirname)

const layout = (arrange: string, before = '') => `${before}
export default [{ api: 1, id: 'a', name: { en: 'A' }, icon: '', usesFaderHeight: false, arrange(input) { ${arrange} } }]`

const problemsOf = (findings: Finding[]) => findings.flatMap(({ problems }) => problems)

test('文件的第一個範例_直接存成檔案就通過檢查', async () => {
  const page = readFileSync(path.join(root, 'docs/layout-plugins.md'), 'utf8')
  const [, code] = /```js\r?\n([\s\S]*?)```/.exec(page)!
  const findings = await checkLayouts('com.example.my-layouts', code)
  expect(problemsOf(findings)).toEqual([])
  expect(findings.length).toBeGreaterThan(1)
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
