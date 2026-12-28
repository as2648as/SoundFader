/** 測試用的排法，接在內建的後面。 */
import type { Page } from '@playwright/test'
import type { Input, LayoutPlugin } from '../../ui/layout-plugins/api.ts'
import { createTestCells } from '../../ui/layout-plugins/test-cells.ts'
import { openPanel } from './setup.ts'

/** 在頁面內執行，不能使用外面的變數。 */
function install(cells: LayoutPlugin) {
  type Arrange = LayoutPlugin['arrange']
  const failing = (id: string, name: string, arrange: Arrange): LayoutPlugin => ({
    api: 1,
    id,
    name: { en: name },
    icon: '',
    usesFaderHeight: false,
    arrange,
  })
  window.extraLayouts = [
    {
      ...cells,
      arrange(input) {
        window.layoutInput = input
        return cells.arrange(input)
      },
    },
    failing('test-throws', 'Throws', () => {
      throw new Error('測試')
    }),
    failing('test-overlaps', 'Overlaps', ({ groups }) => ({
      height: 900,
      boxes: Object.fromEntries(groups.map(({ id }) => [id, { x: 0, y: 0, width: 300, height: 900, form: 'rows' as const }])),
    })),
    failing('test-slow', 'Slow', ({ groups }) => {
      window.slowRuns = (window.slowRuns ?? 0) + 1
      for (const start = performance.now(); performance.now() - start < 600; );
      return { height: 0, boxes: Object.fromEntries(groups.map(({ id }) => [id, { x: 0, y: 0, width: 0, height: 0, form: 'rows' as const }])) }
    }),
  ]
}

declare global {
  interface Window {
    slowRuns?: number
    /** 測試格子最後一次收到的內容。 */
    layoutInput?: Input
  }
}

/** 重新開啟面板，並加上測試用的排法。 */
export async function openWithFakes(page: Page) {
  await page.addInitScript({ content: `(${install})((${createTestCells})())` })
  await openPanel(page)
}
