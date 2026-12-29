/** 測試用的排法，接在內建的後面。 */
import type { Page } from '@playwright/test'
import type { Box, Input, LayoutPlugin, Result } from '../../ui/layout-plugins/api.ts'
import { createTestCells } from '../../ui/layout-plugins/test-cells.ts'
import { arranged, overview } from './fixtures.ts'
import { openPanel } from './setup.ts'

/** 在頁面內執行，不能使用外面的變數。 */
function install(cells: LayoutPlugin) {
  type Arrange = LayoutPlugin['arrange']
  const failing = (id: string, name: string, arrange: Arrange): LayoutPlugin => ({
    api: 1,
    id,
    name: { en: name },
    icon: '',
    options: [
      {
        key: 'direction',
        label: { en: 'Direction', 'zh-TW': '方向' },
        type: 'choice',
        choices: [
          { value: 'vertical', label: { en: 'Vertical', 'zh-TW': '直向' } },
          { value: 'horizontal', label: { en: 'Horizontal', 'zh-TW': '橫向' } },
        ],
        default: 'horizontal',
      },
    ],
    look: ({ direction }) => ({ form: direction === 'vertical' ? 'strips' : 'rows' }),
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
    {
      ...failing('test-hooks', 'Hooks', ({ area, options, gap, groups }) => {
        const form = options.direction === 'vertical' ? 'strips' : 'rows'
        const boxes: Record<string, Box> = {}
        let y = 0
        for (const { id, forms } of groups) {
          const { width, height } = forms[form]!.natural
          boxes[id] = { x: 0, y, width: Math.min(width, area.width), height, form }
          y += height + gap
        }
        return window.layoutHooks?.finish?.({ height: y, boxes }) ?? { height: y, boxes }
      }),
      ...window.layoutHooks,
      select: (input) => window.layoutHooks?.select?.(input) ?? {},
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
    /** `test-hooks` 每個群組各佔一列，其他能力由各個測試決定。 */
    layoutHooks?: Partial<Pick<LayoutPlugin, 'select' | 'edit' | 'actions' | 'change'>> & {
      /** 改變排好的結果，例如加上分區。 */
      finish?: (result: Result) => Result
    }
  }
}

/** 重新開啟面板，並加上測試用的排法。 */
export async function openWithFakes(page: Page) {
  await page.addInitScript({ content: `(${install})((${createTestCells})())` })
  await openPanel(page)
}

/** 開啟總覽並使用 `test-hooks`。`hooks` 是程式碼，在頁面內執行。 */
export async function openWithHooks(page: Page, direction: 'vertical' | 'horizontal', hooks: string) {
  await page.addInitScript({ content: `window.layoutHooks = ${hooks}` })
  await openWithFakes(page)
  await overview(page, direction)
  await page.evaluate(() => window.panel.updateSettings({ layout: 'soundfader.layouts/test-hooks' }))
  await arranged(page)
}

/** 開啟面板，並加入、啟用一個只有排法的外部插件。`script` 要設定 `window.externalLayouts`。 */
export async function openWithExternal(page: Page, script: string, layout: string) {
  await page.addInitScript({ content: script })
  await openPanel(page)
  await enableExternal(page, 'layouts')
  await page.evaluate((id) => window.panel.updateSettings({ layout: `external/${id}` }), layout)
}

/** 加入並啟用只有一種能力的外部插件，識別碼是 `external`。 */
export const enableExternal = (page: Page, ability: 'layouts' | 'styles' | 'widgets') =>
  page.evaluate(async (provides) => {
    Object.assign(window.fakeCore, { chosenPlugin: 'Demo', chosenAbilities: [provides] })
    await window.fakeCore.request('plugin.add', {})
    await window.fakeCore.request('plugin.enable', { id: 'external' })
  }, ability)
