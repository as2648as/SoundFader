/** 範例插件的排法從外部插件載入，同時用到挑選推桿、自行處理折疊、自己的動作與分區。 */
import type { Page } from '@playwright/test'
import path from 'node:path'
import { build, type Rolldown } from 'vite'
import { openWithExternal } from './fake-layouts.ts'
import { arranged, card, expect, findProblems, openLayouts, overview, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

let script: string

test.beforeAll(async () => {
  const entry = path.join(import.meta.dirname, '../../plugins/demo/layouts.ts')
  const [{ output }] = (await build({
    configFile: false,
    logLevel: 'warn',
    build: { write: false, target: 'es2023', lib: { entry, formats: ['iife'], name: 'externalLayouts' } },
  })) as Rolldown.RolldownOutput[]
  script = output[0].code
})

test.beforeEach(({ page }) => openWithExternal(page, `${script}\nwindow.externalLayouts = externalLayouts`, 'favorites'))

const title = (page: Page, id: string) => card(page, id).getByRole('heading')
const headings = (page: Page) => page.locator('[data-section] h2').allTextContents()
const chooseFromMenu = async (page: Page, id: string, item: string) => {
  await title(page, id).click({ button: 'right' })
  await page.getByRole('menuitem', { name: item }).click()
  await arranged(page)
}

test('加入常用、折疊與清空常用_分成兩區，一次只展開一組，清空後不分區', async ({ page }) => {
  await overview(page, 'vertical')
  await arranged(page)
  expect(await headings(page)).toEqual([])
  await chooseFromMenu(page, 'vmic', '加入或移出常用')
  expect(await headings(page)).toEqual(['常用', '其他'])
  await expect(card(page, 'vmic')).toHaveAccessibleDescription('常用')
  await expect(card(page, 'dac')).toHaveAccessibleDescription('其他')
  expect(await findProblems(page)).toEqual([])

  await title(page, 'dac').click()
  await title(page, 'win').click()
  await title(page, 'win').click()
  await expect(page.locator('.card:not([data-folded])')).toHaveCount(1)
  await expect(card(page, 'win')).not.toHaveAttribute('data-folded')

  await openLayouts(page)
  await page.getByRole('button', { name: '清空常用' }).click()
  await expect(page.locator('[data-section]')).toHaveCount(0)
})

for (const direction of ['vertical', 'horizontal'] as const) {
  test(`${direction} 各種寬度與折疊_不重疊、不被切掉，數量不蓋到名稱`, async ({ page }) => {
    await overview(page, direction)
    await page.evaluate(() => {
      // 有些程式沒有執行
      window.fakeCore.setWindows(true)
      window.fakeCore.addManyOutputs()
      window.panel.setSolo('f2', true)
      for (const id of ['dac', 'vmic']) window.panel.actOnLayout!({ kind: 'action', key: 'favorite', id })
    })
    await arranged(page)
    // w3 沒有執行
    await expect(card(page, 'ws').locator('[data-channel=w1]')).toBeVisible()
    await expect(card(page, 'ws').locator('[data-channel=w3]')).toHaveCount(0)
    for (const width of [400, 620, 1180]) {
      await page.setViewportSize({ width, height: 520 })
      for (const folded of [false, true]) {
        await page.evaluate((to) => window.panel.setFolded(window.panel.groups.map(({ id }) => id), to), folded)
        expect(await findProblems(page), `${width} 折疊 ${folded}`).toEqual([])
        const covered = await page.locator('.card').evaluateAll((cards) =>
          cards
            .filter((one) => {
              const arrow = one.querySelector('[aria-expanded]')
              // 只有總輸出的群組沒有箭頭
              if (!arrow) return !['m1', 'ws4', 'ws5'].includes((one as HTMLElement).dataset.group!)
              return one.querySelector('h3')!.getBoundingClientRect().left < arrow.getBoundingClientRect().right - 1
            })
            .map((one) => one.getAttribute('aria-label')),
        )
        expect(covered, `${width} 折疊 ${folded}`).toEqual([])
      }
    }
  })
}
