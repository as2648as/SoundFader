/** 工具列：目前的排法要放的按鈕與切換排法，以及放不下時怎麼收。 */
import type { Page } from '@playwright/test'
import type { LayoutPlugin } from '../../ui/layout-plugins/api.ts'
import { enableExternal } from './fake-layouts.ts'
import { arranged, expect, openLayouts, recordRequests, statusBarProblems, test } from './fixtures.ts'
import { openPanel } from './setup.ts'

/** 有方向、高度與對齊的內建排法。 */
const BUILTIN = ['list', 'tabs', 'flow', 'grid'] as const
const NAMES = ['清單', '分頁', '依序排列', '自由擺放', '正在播放']
const settings = (page: Page) => page.evaluate(async () => (await window.fakeCore.request('state.get', {})).settings)
const switchers = (page: Page) => page.getByRole('group', { name: '切換排法' })
const switcher = (page: Page, name: string) => switchers(page).getByRole('button', { name, exact: true })
const direction = (page: Page, name: string) => page.locator('footer').getByRole('button', { name, exact: true })

/** 工具列看得到的按鈕，由左到右。 */
const labels = (page: Page) =>
  page.locator('footer button').evaluateAll((all) =>
    all.filter((one) => (one as HTMLElement).offsetWidth > 0).map((one) => one.getAttribute('aria-label') ?? one.textContent!.trim()),
  )

test('第一次使用_方向、全部排法、排法面板、編輯、設定與訊息依序排列', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 700 })
  expect(await labels(page)).toEqual(['直向', '橫向', '釘選輸出', ...NAMES, '排法與推桿樣式', '編輯版面', '設定', '訊息'])
  await expect(switcher(page, '清單')).toHaveAttribute('aria-pressed', 'true')
  await expect(switcher(page, '依序排列')).toHaveAttribute('aria-pressed', 'false')
  await expect(direction(page, '直向')).toHaveAttribute('aria-pressed', 'true')
  expect(await statusBarProblems(page)).toEqual([])
})

test('編輯版面時_推桿對齊放在編輯工具旁邊，離開後收起', async ({ panel, page }) => {
  await page.setViewportSize({ width: 1180, height: 700 })
  const align = page.locator('footer').getByRole('group', { name: '推桿對齊' })
  await expect(align).toHaveCount(0)
  await panel.startEditing()
  await expect(align.getByRole('button', { name: '置中' })).toHaveAttribute('aria-pressed', 'true')
  await align.getByRole('button', { name: '靠右' }).click()
  await expect.poll(async () => (await settings(page)).layoutOptions).toEqual({ 'soundfader.layouts/list': { faderAlign: 'right' } })
  await direction(page, '橫向').click()
  await expect(align).toHaveCount(0)
  await page.getByRole('button', { name: '完成' }).click()
  await direction(page, '直向').click()
  await expect(align).toHaveCount(0)
})

test('每種內建排法各自記住方向、高度與對齊_切換後與重新載入後都不變', async ({ panel, page }) => {
  await page.setViewportSize({ width: 1180, height: 800 })
  const wanted = Object.fromEntries(BUILTIN.map((id, index) => [id, {
    direction: index % 2 ? 'vertical' : 'horizontal',
    faderAlign: (['left', 'center', 'right'] as const)[index % 3],
    ...(id !== 'grid' && { verticalHeight: 200 + index * 10, horizontalHeight: 60 + index }),
  }]))
  for (const [id, options] of Object.entries(wanted)) await page.evaluate(([to, all]) => window.useLayout(to, all), [id, options] as const)
  const check = async () => {
    for (const [id, options] of Object.entries(wanted)) {
      await page.evaluate((to) => window.panel.updateSettings({ layout: `soundfader.layouts/${to}` }), id)
      await arranged(page)
      expect((await settings(page)).layoutOptions[`soundfader.layouts/${id}`], id).toEqual(options)
      await expect(panel.slider('f1'), id).toHaveAttribute('aria-orientation', options.direction)
      await expect(direction(page, options.direction === 'vertical' ? '直向' : '橫向'), id).toHaveAttribute('aria-pressed', 'true')
    }
  }
  await check()
  const saved = await settings(page)
  await page.reload()
  await page.locator('[data-channel]').first().waitFor()
  await page.evaluate(({ layout, layoutOptions }) => window.panel.updateSettings({ layout, layoutOptions }), saved)
  await check()
})

test('用鍵盤換排法_面板與狀態列都可以，全部排法一直固定列出', async ({ page }) => {
  await page.setViewportSize({ width: 900, height: 700 })
  await page.getByRole('button', { name: '排法與推桿樣式' }).focus()
  await page.keyboard.press('Enter')
  const popup = page.getByRole('group', { name: '排法與推桿樣式' })
  await expect(popup.locator('.layouts > button')).toHaveText(NAMES)
  const choice = (name: string) => popup.getByRole('button', { name, exact: true })
  await expect(choice('清單')).toHaveAttribute('aria-pressed', 'true')
  await choice('自由擺放').press('Enter')
  await expect(choice('自由擺放')).toHaveAttribute('aria-pressed', 'true')
  await expect(choice('清單')).toHaveAttribute('aria-pressed', 'false')
  await expect(switcher(page, '自由擺放')).toHaveAttribute('aria-pressed', 'true')
  expect((await settings(page)).layout).toBe('soundfader.layouts/grid')
  await page.keyboard.press('Escape')
  await expect(popup).toHaveCount(0)
  await switcher(page, '分頁').press('Space')
  await expect(switcher(page, '分頁')).toHaveAttribute('aria-pressed', 'true')
  await expect(switcher(page, '自由擺放')).toHaveAttribute('aria-pressed', 'false')
  expect((await settings(page)).layout).toBe('soundfader.layouts/tabs')
  expect(await switchers(page).getByRole('button').evaluateAll((all) => all.map((one) => one.getAttribute('aria-label')))).toEqual(NAMES)
})

test('排法面板_顯示提供的插件，選項只列出目前有作用的', async ({ page }) => {
  await page.setViewportSize({ width: 1180, height: 800 })
  const popup = await openLayouts(page)
  await expect(popup).toContainText('來自：基本排法')
  await popup.getByRole('button', { name: '依序排列', exact: true }).click()
  await popup.getByRole('group', { name: '方向' }).getByRole('button', { name: '直向' }).click()
  await expect(popup.getByRole('group', { name: '推桿對齊' })).toBeVisible()
  await expect(popup.getByRole('slider', { name: '推桿高度' })).toHaveCount(1)
  await popup.getByRole('group', { name: '方向' }).getByRole('button', { name: '橫向' }).click()
  await expect(popup.getByRole('group', { name: '推桿對齊' })).toHaveCount(0)
  await expect(popup.getByRole('slider', { name: '推桿高度' })).toHaveAttribute('max', '110')
  await popup.getByRole('button', { name: '自由擺放', exact: true }).click()
  await expect(popup.getByRole('slider', { name: '推桿高度' })).toHaveCount(0)
})

test('在排法面板換推桿樣式_立即套用而且面板不關，「選項與預覽」開到樣式頁', async ({ panel, page }) => {
  await page.setViewportSize({ width: 1180, height: 800 })
  const popup = await openLayouts(page)
  const styles = popup.getByRole('group', { name: '推桿樣式' })
  await expect(styles.getByRole('button')).toHaveText(['音量表在內', '分開', '音量表為主', '旋鈕'])
  await expect(styles.getByRole('button', { name: '音量表在內' })).toHaveAttribute('aria-pressed', 'true')
  await styles.getByRole('button', { name: '旋鈕' }).press('Enter')
  await expect(panel.channel('f1').locator('.dial')).toBeVisible()
  await expect(styles.getByRole('button', { name: '旋鈕' })).toHaveAttribute('aria-pressed', 'true')
  expect((await settings(page)).style).toBe('soundfader.styles/knob')
  await popup.getByRole('button', { name: '選項與預覽' }).press('Enter')
  await expect(page.getByRole('heading', { name: '樣式', level: 2 })).toBeVisible()
  await expect(page.getByRole('group', { name: '預覽的狀態' })).toBeVisible()
  // 從齒輪開啟時仍是「一般」
  await page.keyboard.press('Escape')
  await page.locator('footer').getByRole('button', { name: '設定' }).click()
  await expect(page.getByRole('heading', { name: '一般', level: 2 })).toBeVisible()
})

test('沒有可用的樣式_面板說明原因，到樣式頁可以重新啟動', async ({ page }) => {
  await page.evaluate(() => window.fakeCore.breakModules('soundfader.styles'))
  const popup = await openLayouts(page)
  await expect(popup).toContainText('目前沒有可用的樣式')
  await popup.getByRole('button', { name: '選項與預覽' }).click()
  const pane = page.getByRole('tabpanel')
  await expect(pane).toContainText('無法使用')
  const sent = await recordRequests(page)
  await pane.getByRole('button', { name: '重新啟動' }).click()
  await expect.poll(() => sent.jsonValue()).toContainEqual(expect.objectContaining({ method: 'plugin.restart', params: { id: 'soundfader.styles' } }))
})

for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
  test(`語言 ${language}_各種寬度、排法與編輯都不超出、不重疊`, async ({ page }) => {
    await page.evaluate((to) => {
      window.fakeCore.setWindows(true)
      window.panel.updateSettings({ language: to })
    }, language)
    for (const [width, height] of [[400, 428], [440, 520], [520, 520], [620, 428], [760, 640], [1180, 800]]) {
      await page.setViewportSize({ width, height })
      for (const layout of BUILTIN) {
        await page.evaluate((to) => window.useLayout(to, { direction: 'vertical' }), layout)
        for (const editing of [false, true]) {
          await page.evaluate((to) => (to ? window.panel.editor.enter() : window.panel.editor.leave()), editing)
          expect(await statusBarProblems(page), `${width} ${layout} ${editing ? '編輯中' : ''}`).toEqual([])
        }
      }
    }
  })
}

test('20 種外部排法並宣告各種按鈕_放不下的收起來，目前的一定看得到，面板都找得到', async ({ page }) => {
  await page.addInitScript(() => {
    const label = (en: string) => ({ en })
    window.externalLayouts = Array.from({ length: 20 }, (_, index): LayoutPlugin => ({
      api: 1,
      id: `many-${index}`,
      name: label(`Many ${index}`),
      icon: 'M1 1h32v20H1z',
      options: [
        { id: 'size', name: label('Size of every group'), type: 'choice', bar: true, default: 'a', items: [{ id: 'a', name: label('Small') }, { id: 'b', name: label('Large') }] },
        { id: 'wide', name: label('A very long name that never fits'), type: 'switch', bar: true, default: false },
        { id: 'count', name: label('Count'), type: 'number', bar: true, min: 1, max: 9, step: 1, default: 3 },
      ],
      actions: [{ key: 'tidy', label: label('Tidy up'), scope: 'overview', bar: true }],
      change: () => ({ shared: { tidied: true } }),
      arrange({ area, gap, groups }) {
        const boxes: ReturnType<LayoutPlugin['arrange']>['boxes'] = {}
        let y = 0
        for (const { id, forms } of groups) {
          const { height } = forms.rows!.natural
          boxes[id] = { x: 0, y, width: area.width, height, form: 'rows' }
          y += height + gap
        }
        return { height: y, boxes }
      },
    }))
  })
  await openPanel(page)
  await enableExternal(page, 'layouts')
  await expect.poll(() => page.evaluate(() => window.panel.layouts.length)).toBe(25)
  await page.evaluate(() => window.panel.updateSettings({ layout: 'external/many-19' }))
  for (const width of [400, 620, 900, 1400]) {
    await page.setViewportSize({ width, height: 520 })
    for (const layout of ['external/many-19', 'external/many-0', 'soundfader.layouts/list']) {
      await page.evaluate((to) => window.panel.updateSettings({ layout: to }), layout)
      expect(await statusBarProblems(page), `${width} ${layout}`).toEqual([])
      await expect(page.locator(`footer [data-layout="${layout}"]`)).toBeVisible()
    }
  }
  // 放得下時，每一種選項與動作都可以直接操作
  await page.evaluate(() => window.panel.updateSettings({ layout: 'external/many-3' }))
  const footer = page.locator('footer')
  await footer.getByRole('combobox', { name: 'Size of every group' }).selectOption('b')
  await footer.getByRole('button', { name: /never fits/ }).click()
  await footer.getByRole('spinbutton', { name: 'Count' }).fill('7')
  await page.keyboard.press('Enter')
  await footer.getByRole('button', { name: 'Tidy up' }).click()
  await expect.poll(async () => (await settings(page)).layoutOptions['external/many-3']).toEqual({ size: 'b', wide: true, count: 7 })
  await expect.poll(() => page.evaluate(() => window.panel.layoutShared)).toEqual({ tidied: true })
  const popup = await openLayouts(page)
  await expect(popup).toBeInViewport({ ratio: 1 })
  await expect(popup.locator('.layouts > button')).toHaveCount(25)
  await expect(popup.getByRole('button', { name: 'Tidy up' })).toBeVisible()
})
