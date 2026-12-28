/** 每種排法在 Web Worker 裡的結果要和直接執行相同，之後才能開放外部的排法。新增排法時不必改這裡。 */
import { expect, test } from '@playwright/test'
import path from 'node:path'
import { build, type Rolldown } from 'vite'
import { actionsFor, brokenCases, casesFor } from '../../ui/layout-plugins/conformance.ts'
import { LAYOUT_PLUGINS } from '../../ui/layout-plugins/index.ts'
import { createTestCells } from '../../ui/layout-plugins/test-cells.ts'
import type { Job } from './layout-worker.ts'

let script: string

test.beforeAll(async () => {
  const { output } = (await build({
    configFile: false,
    logLevel: 'warn',
    build: { write: false, target: 'es2023', rolldownOptions: { input: path.join(import.meta.dirname, 'layout-worker.ts') } },
  })) as Rolldown.RolldownOutput
  script = output[0].code
})

for (const plugin of [...LAYOUT_PLUGINS, createTestCells()]) {
  test(`排法 ${plugin.id}_在 Web Worker 執行的結果和直接執行相同`, async ({ page }) => {
    await page.route('**/*', (route) => {
      const { pathname } = new URL(route.request().url())
      if (pathname === '/') return route.fulfill({ contentType: 'text/html', body: '' })
      if (pathname === '/worker.js') return route.fulfill({ contentType: 'text/javascript', body: script })
      return route.abort()
    })
    await page.goto('http://layouts.test/')
    const some = casesFor(plugin).filter((_, index) => index % 5 === 0)
    const cases = [...some, ...some.slice(0, 30).flatMap(brokenCases)]
    const jobs = cases.flatMap(({ input }): Job[] => [
      { plugin: plugin.id, input },
      ...actionsFor(plugin, input).map((action) => ({ plugin: plugin.id, input, action })),
    ])
    const results = await page.evaluate(
      // 內容的型別太深，傳文字進去
      (all) =>
        new Promise<unknown[]>((resolve, reject) => {
          const worker = new Worker('/worker.js', { type: 'module' })
          worker.onmessage = ({ data }) => resolve(data)
          worker.onerror = (event) => reject(new Error(event.message))
          worker.postMessage(JSON.parse(all))
        }),
      JSON.stringify(jobs),
    )
    expect(results).toEqual(jobs.map(({ input, action }) => (action ? plugin.change!(input, action) : plugin.arrange(input))))
  })
}
