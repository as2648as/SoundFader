import { expect, test } from 'vitest'
import { anchorsOf, findBrokenLinks } from './check-docs.ts'

const check = (files: Record<string, string>, file = 'README.md') => findBrokenLinks(file, (wanted) => files[wanted] ?? null)

test.each([
  ['Markdown 連結', '[a](docs/gone.md)'],
  ['Markdown 圖片', '![a](docs/gone.md)'],
  ['HTML 圖片', '<img width="9" src="docs/gone.md">'],
  ['依系統設定換的圖片', '<source srcset="docs/gone.md">'],
  ['HTML 連結', '<a href="docs/gone.md">a</a>'],
])('%s指到不存在的檔案_回報所在行', (_kind, text) => {
  expect(check({ 'README.md': `\r\n${text}` })).toEqual(['README.md:2：找不到「docs/gone.md」'])
})

test('同一行有好幾個連結_每個都檢查', () => {
  expect(check({ 'README.md': '[![a](b.png)](c.md) [d](e.md)', 'c.md': '' })).toHaveLength(2)
})

test('依所在的資料夾找檔案_指到 repo 外面的算不存在', () => {
  const files = { 'docs/a.md': '[a](../README.md) [b](b.md) [c](../../c.md)', 'README.md': '', 'docs/b.md': '' }
  expect(check(files, 'docs/a.md')).toEqual(['docs/a.md:1：找不到「../../c.md」'])
})

test('章節_照 GitHub 的代號比對，程式碼裡的不算標題', () => {
  const text = '# AI 工具\n## 記憶體與 CPU 用量\n## Memory & `CPU`\n## 更新\n## 更新\n```sh\n# 註解\n```\n'
  expect([...anchorsOf(text)]).toEqual(['ai-工具', '記憶體與-cpu-用量', 'memory--cpu', '更新', '更新-1'])
  expect(check({ 'README.md': '[a](b.md#更新-1) [c](b.md#註解)', 'b.md': text })).toEqual(['README.md:1：沒有「b.md#註解」這一節'])
  expect(check({ 'README.md': '[a](#gone)' })).toEqual(['README.md:1：沒有「#gone」這一節'])
})

test('外部網址與程式碼裡的連結_不檢查', () => {
  expect(check({ 'README.md': '[a](https://example.com/a) `[b](b.md)`\n```md\n[c](c.md)\n```' })).toEqual([])
})
