/** 清單的「釘選輸出」：主畫面固定顯示釘選的，點其他的在那一列旁邊浮出；以及找到輸出與推桿時的閃動。 */
import type { Page } from '@playwright/test'
import { arranged, expect, painted, test } from './fixtures.ts'
import { FLYOUT_URL } from './setup.ts'

const LIST = 'soundfader.layouts/list'

test.use({ viewport: { width: 1180, height: 800 } })

const row = (page: Page, id: string) => page.locator(`.list [data-output=${id}]`)
const name = (page: Page, id: string) => row(page, id).locator('.name')
const card = (page: Page) => page.locator('[data-beside]')

const pin = (page: Page, open: string[], options: Record<string, unknown> = {}) =>
  page.evaluate(
    ([layout, ids, more]) => {
      window.useLayout('list', { direction: 'horizontal', pinned: true, ...more })
      window.panel.saveShared(layout, { version: 1, open: ids, folded: [] })
    },
    [LIST, open, options] as const,
  )

/** 主畫面的輸出與位置；浮出的不算。 */
async function places(page: Page) {
  await arranged(page)
  return page.locator('main .card').evaluateAll((all) => all.map((one) => [(one as HTMLElement).dataset.group, (one as HTMLElement).offsetLeft, (one as HTMLElement).offsetTop, (one as HTMLElement).offsetWidth]))
}
const shown = async (page: Page) => (await places(page)).map(([id]) => id)

const savedOpen = (page: Page) =>
  page.evaluate(async (layout) => ((await window.fakeCore.request('state.get', {})).layoutShared[layout] as { open: string[] } | undefined)?.open, LIST)

/** 正在閃動的元素。 */
const flashing = (page: Page) =>
  page.evaluate(() =>
    document
      .getAnimations()
      .filter((one) => (one.effect as KeyframeEffect).getKeyframes().some((frame) => 'outlineOffset' in frame))
      .map((one) => {
        const { dataset } = (one.effect as KeyframeEffect).target as HTMLElement
        return dataset.group ?? dataset.channel
      }),
  )

test.describe('釘選', () => {
  test('點沒有釘選的_在那一列旁邊浮出可以操作的卡片，主畫面不變；再點別的就換成別的', async ({ panel, page }) => {
    await pin(page, ['dac', 'win'])
    const before = await places(page)
    await name(page, 'vmic').click()
    await expect(card(page)).toHaveAttribute('aria-label', '虛擬麥克風')
    await painted(page)
    const [box, line] = [(await card(page).boundingBox())!, (await row(page, 'vmic').boundingBox())!]
    expect(box.width).toBeCloseTo(360, 0)
    expect(box.x).toBeGreaterThanOrEqual(line.x + line.width)
    expect(Math.abs(box.y - line.y)).toBeLessThan(2)
    expect(await places(page)).toEqual(before)
    await card(page).locator('[data-channel=f9]').getByRole('button', { name: '靜音' }).click()
    await expect.poll(async () => (await panel.core()).faders.f9.mute).toBe(true)
    await expect(card(page)).toBeVisible()
    await name(page, 'phone').click()
    await expect(card(page)).toHaveAttribute('aria-label', '手機')
    await expect(card(page)).toHaveCount(1)
    expect(await savedOpen(page)).toEqual(['dac', 'win'])
  })

  /** 在同一列打開、收起再打開；主畫面與小面板相同。 */
  async function opensAndCloses(page: Page, id: string) {
    const press = [() => name(page, id).click(), () => page.keyboard.press('Enter'), () => page.keyboard.press('Space')]
    for (const act of press) {
      await act()
      await expect(card(page)).toHaveCount(1)
      await expect(name(page, id)).toHaveAttribute('aria-expanded', 'true')
      const at = await page.locator('.list').evaluate((list) => list.scrollTop)
      await act()
      await expect(card(page)).toHaveCount(0)
      await expect(name(page, id)).toHaveAttribute('aria-expanded', 'false')
      // 選到的不變，清單不捲動，焦點留在那一列
      expect(await page.evaluate(() => window.panel.selectedGroup?.id)).toBe(id)
      expect(await page.locator('.list').evaluate((list) => list.scrollTop)).toBe(at)
      await expect(name(page, id)).toBeFocused()
    }
  }

  test('再點同一列_收起浮出的卡片，再點又打開；按 Enter 或空白鍵相同', async ({ page }) => {
    await pin(page, ['dac', 'win'])
    const before = await places(page)
    await opensAndCloses(page, 'vmic')
    expect(await places(page)).toEqual(before)
    expect(await savedOpen(page)).toEqual(['dac', 'win'])
  })

  test('小面板寬 400 也用清單_再點同一列收起', async ({ page }) => {
    await page.setViewportSize({ width: 400, height: 620 })
    await page.goto(FLYOUT_URL)
    await page.locator('[data-flyout]').waitFor()
    await page.evaluate(async (layout) => {
      await window.fakeCore.request('settings.update', { flyout: layout, flyoutOptions: { [layout]: { pinned: true } } })
      window.panel.saveShared(layout, { version: 1, open: ['dac'], folded: [] })
    }, LIST)
    await name(page, 'vmic').waitFor()
    await opensAndCloses(page, 'vmic')
  })

  test('方向鍵_移到哪個就打開哪個，不切換；只剩釘選的那一列時按了也仍然顯示', async ({ page }) => {
    await pin(page, ['dac', 'win'])
    await name(page, 'vmic').click()
    await page.keyboard.press('ArrowDown')
    await expect(card(page)).toHaveAttribute('aria-label', '手機')
    await page.keyboard.press('ArrowUp')
    await expect(card(page)).toHaveAttribute('aria-label', '虛擬麥克風')
    // 只剩一列時，下一列就是自己；釘選的一定列出，所以剩下的不會是浮出的那一個
    await page.evaluate(async () => {
      for (const id of ['win', 'vmic', 'phone']) await window.fakeCore.request('group.update', { id, hidden: true })
    })
    await expect(page.locator('.list .name')).toHaveCount(1)
    await name(page, 'dac').focus()
    await page.keyboard.press('ArrowDown')
    await expect(name(page, 'dac')).toBeFocused()
    await expect(name(page, 'dac')).toHaveAttribute('aria-pressed', 'true')
    await expect(card(page)).toHaveCount(0)
  })

  test('點已經釘選的_捲到看得見的位置並閃動，浮出的收起', async ({ page }) => {
    await page.setViewportSize({ width: 620, height: 520 })
    await pin(page, ['dac', 'win', 'vmic'])
    await name(page, 'phone').click()
    await expect(card(page)).toBeVisible()
    await arranged(page)
    await expect(page.locator('main [data-group=vmic]')).not.toBeInViewport({ ratio: 1 })
    await name(page, 'vmic').click()
    await expect(card(page)).toHaveCount(0)
    expect(await flashing(page)).toEqual(['vmic'])
    await expect(page.locator('main [data-group=vmic] h3')).toBeInViewport()
  })

  test('點主畫面、按 － 或 Esc 收起_點主畫面的同一下仍然能拖動推桿，焦點在卡片裡時回到那一列', async ({ panel, page }) => {
    await pin(page, ['dac', 'win'])
    await name(page, 'vmic').click()
    await expect(card(page)).toBeVisible()
    const before = (await panel.coreLevel('f6')) as number
    const move = await panel.grab('f6')
    await expect(card(page)).toHaveCount(0)
    await move(-40, 0)
    await page.mouse.up()
    await expect.poll(() => panel.coreLevel('f6')).toBeLessThan(before)

    await name(page, 'vmic').click()
    await card(page).getByRole('button', { name: '虛擬麥克風：收起' }).click()
    await expect(card(page)).toHaveCount(0)
    await expect(name(page, 'vmic')).toBeFocused()

    await name(page, 'vmic').click()
    await card(page).getByRole('slider').first().focus()
    await page.keyboard.press('Escape')
    await expect(card(page)).toHaveCount(0)
    await expect(name(page, 'vmic')).toBeFocused()
  })

  test('卡片裡開了選單_Esc 先關選單，再收起卡片，最後才離開編輯版面', async ({ page }) => {
    await pin(page, ['dac', 'win'])
    await page.getByRole('button', { name: '編輯版面', exact: true }).click()
    await name(page, 'vmic').click()
    await card(page).getByRole('heading').click({ button: 'right' })
    await expect(page.getByRole('menu')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('menu')).toHaveCount(0)
    await expect(card(page)).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(card(page)).toHaveCount(0)
    await expect(page.getByRole('button', { name: '完成' })).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('button', { name: '完成' })).toHaveCount(0)
  })

  test('＋ 與 －_平常與編輯版面時都能加減釘選的輸出，只剩一個時不能拿掉', async ({ page }) => {
    await pin(page, ['dac', 'win'])
    await name(page, 'vmic').click()
    await row(page, 'vmic').getByRole('button', { name: '同時顯示「虛擬麥克風」' }).click()
    await expect.poll(() => shown(page)).toEqual(['dac', 'win', 'vmic'])
    await expect(card(page)).toHaveCount(0)
    await page.getByRole('button', { name: '編輯版面', exact: true }).click()
    for (const [id, text] of [['dac', 'Topping DAC'], ['win', '螢幕']] as const) {
      await row(page, id).hover()
      const button = row(page, id).getByRole('button', { name: `收起「${text}」` })
      const [minus, grip] = [(await button.boundingBox())!, (await row(page, id).locator('.grip').boundingBox())!]
      expect(minus.x + minus.width).toBeLessThanOrEqual(grip.x + 1)
      await button.click()
    }
    await expect.poll(() => shown(page)).toEqual([])
    expect(await savedOpen(page)).toEqual(['vmic'])
    await expect(row(page, 'vmic').locator('.toggle')).toHaveCount(0)
  })

  test('釘選的裝置拔掉再接回_名單不變；全部拔掉時點哪個就看哪個，接回來恢復', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await pin(page, ['dac', 'ws'])
    await expect.poll(() => shown(page)).toEqual(['dac', 'ws'])
    await page.evaluate(() => window.panel.selectGroup('ws'))
    await page.evaluate(() => window.fakeCore.setWindows(false))
    // 主程式改選第一個輸出，不是使用者選的
    await expect(page.locator('main [data-group=dac]')).toBeVisible()
    await expect(card(page)).toHaveCount(0)
    await page.evaluate((layout) => window.panel.saveShared(layout, { version: 1, open: ['ws'], folded: [] }), LIST)
    await name(page, 'win').click()
    await expect(page.locator('main [data-channel=f5]')).toBeVisible()
    await expect(card(page)).toHaveCount(0)
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await expect(page.locator('main [data-group=ws]')).toBeVisible()
    expect(await savedOpen(page)).toEqual(['ws'])
  })

  test('打開時釘住目前看到的，關閉後主畫面不變', async ({ page }) => {
    await page.evaluate(() => window.useLayout('list', { direction: 'horizontal' }))
    await name(page, 'win').click()
    const button = page.getByRole('button', { name: '釘選輸出' })
    await button.click()
    await expect(button).toHaveAttribute('aria-pressed', 'true')
    await expect.poll(() => savedOpen(page)).toEqual(['win'])
    await name(page, 'dac').click()
    await expect(card(page)).toBeVisible()
    await button.click()
    await expect(card(page)).toHaveCount(0)
    await expect(name(page, 'win')).toHaveAttribute('aria-pressed', 'true')
    await expect(page.locator('main [data-channel=f5]')).toBeVisible()
  })

  test('在設定頁打開_回到主畫面後釘住原本看的那一個', async ({ page }) => {
    await page.evaluate(() => window.useLayout('list', { direction: 'horizontal' }))
    await name(page, 'win').click()
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await page.getByRole('tab', { name: '排法' }).click()
    await page.getByRole('switch', { name: '釘選輸出' }).click()
    await page.getByRole('button', { name: '返回' }).click()
    await expect.poll(() => savedOpen(page)).toEqual(['win'])
    await expect(card(page)).toHaveCount(0)
  })

  test('用方向鍵移動_浮出或閃動，焦點留在清單，再按 Tab 走進卡片', async ({ page }) => {
    await pin(page, ['dac', 'win'])
    await name(page, 'win').focus()
    await page.keyboard.press('ArrowDown')
    await expect(name(page, 'vmic')).toBeFocused()
    await expect(card(page)).toHaveAttribute('aria-label', '虛擬麥克風')
    for (let presses = 0; presses < 4; presses++) {
      await page.keyboard.press('Tab')
      if (await card(page).evaluate((one) => one.contains(document.activeElement))) break
    }
    expect(await card(page).evaluate((one) => one.contains(document.activeElement))).toBe(true)
  })

  test('從訊息跳到沒有釘選的推桿_浮出它的卡片並閃動那一支，不換成備用的排法', async ({ page }) => {
    await pin(page, ['dac', 'win'])
    await page.evaluate(() => window.fakeCore.propose())
    await page.getByRole('button', { name: '同意並套用' }).click()
    await page.getByRole('button', { name: '新增推桿「Chat → 虛擬麥克風」' }).click()
    await expect(card(page).locator('[data-channel=ai]')).toBeVisible()
    await expect(page.locator('[data-stage]')).toHaveAttribute('data-stage', LIST)
    expect(await flashing(page)).toEqual(['ai'])
  })

  for (const [width, height, wide] of [[620, 520, 360], [400, 428, 318]] as const) {
    test(`視窗 ${width} x ${height}_卡片完整留在主畫面裡，不蓋住清單`, async ({ page }) => {
      await page.setViewportSize({ width, height })
      for (const side of ['left', 'right']) {
        await pin(page, ['dac', 'win'], { side })
        await name(page, 'phone').click()
        await painted(page)
        const [box, area, list] = [(await card(page).boundingBox())!, (await page.locator('[data-stage]').boundingBox())!, (await page.locator('.list').boundingBox())!]
        expect(Math.abs(box.width - wide), side).toBeLessThanOrEqual(3)
        expect(box.y).toBeGreaterThanOrEqual(area.y)
        expect(box.y + box.height).toBeLessThanOrEqual(area.y + area.height)
        if (side === 'left') expect(box.x).toBeGreaterThanOrEqual(list.x + list.width)
        else expect(box.x + box.width).toBeLessThanOrEqual(list.x)
        await page.keyboard.press('Escape')
      }
    })
  }
})

test.describe('閃動', () => {
  test('連續點同一個已釘選的輸出_同時只有一個動畫，出現一次後消失', async ({ page }) => {
    await pin(page, ['dac', 'win'])
    await name(page, 'win').click()
    for (let count = 0; count < 4; count++) await name(page, 'win').click()
    expect(await flashing(page)).toEqual(['win'])
    await expect.poll(() => flashing(page)).toEqual([])
  })

  test('系統關閉動畫_仍然看得到外框，停一下才消失', async ({ page }) => {
    await page.emulateMedia({ reducedMotion: 'reduce' })
    await pin(page, ['dac', 'win'])
    await name(page, 'win').click()
    expect(await flashing(page)).toEqual(['win'])
    const outline = () => page.locator('main [data-group=win]').evaluate((one) => getComputedStyle(one).outlineStyle)
    expect(await outline()).toBe('solid')
    await expect.poll(outline).toBe('none')
  })

  test('只看一個輸出時_閃動整個輸出，連續點也不疊加', async ({ page }) => {
    await pin(page, ['dac'])
    for (let count = 0; count < 3; count++) await name(page, 'dac').click()
    expect(await flashing(page)).toEqual(['dac'])
  })
})
