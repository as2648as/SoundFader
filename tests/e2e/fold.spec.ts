import type { Page } from '@playwright/test'
import { arranged, chooseLayout, expect, openLayouts, painted, test } from './fixtures.ts'

const LANGUAGES = ['zh-TW', 'zh-CN', 'ja', 'en'] as const

test.use({ viewport: { width: 1180, height: 800 } })

test.beforeEach(({ page }) => page.evaluate(() => window.useView('overview')))

const card = (page: Page, id: string) => page.locator(`[data-group=${id}]`)
const arrow = (page: Page, id: string) => card(page, id).locator('[aria-expanded]')
const title = (page: Page, id: string) => card(page, id).getByRole('heading')
const channels = (page: Page, id: string) =>
  card(page, id)
    .locator('[data-channel]')
    .evaluateAll((all) => all.map((channel) => (channel as HTMLElement).dataset.channel))

/** 核心存下的狀態，不只是畫面。 */
const foldedGroups = (page: Page) =>
  page.evaluate(async () => {
    const { groups, groupOrder } = await window.fakeCore.request('state.get', {})
    return groupOrder.filter((id) => groups[id].folded)
  })

const fold = (page: Page, ...ids: string[]) =>
  page.evaluate((all) => window.panel.setFolded(all, true), ids)

const chooseFromMenu = async (page: Page, id: string, item: string) => {
  await title(page, id).click({ button: 'right' })
  await page.getByRole('menuitem', { name: item, exact: true }).click()
}

/** 找出重疊、超出群組或視窗，以及擠不下的內容。 */
async function findProblems(page: Page, masterOnly = ['m1', 'ws4', 'ws5']) {
  await arranged(page)
  return page.evaluate((masterOnly) => {
    const problems: string[] = []
    const view = document.querySelector('.view')!
    if (view.scrollWidth > view.clientWidth + 1) problems.push('出現橫向捲軸')
    const limit = view.getBoundingClientRect()
    const cards = [...view.querySelectorAll<HTMLElement>('.card')]
    const boxes = cards.map((element) => element.getBoundingClientRect())
    boxes.forEach((a, index) => {
      if (a.left < limit.left - 1 || a.right > limit.right + 1) problems.push(`群組 ${index} 超出視窗`)
      boxes.slice(index + 1).forEach((b, offset) => {
        const apart = a.right <= b.left + 1 || b.right <= a.left + 1 || a.bottom <= b.top + 1 || b.bottom <= a.top + 1
        if (!apart) problems.push(`群組 ${index} 和 ${index + offset + 1} 重疊`)
      })
    })
    cards.forEach((element, index) => {
      const box = boxes[index]
      const where = `${element.getAttribute('aria-label')} ${Math.round(box.width)}`
      const toggle = element.querySelector('[aria-expanded]')
      const name = element.querySelector('h3')!
      // 只有總輸出的群組沒有箭頭
      if (!toggle && !masterOnly.includes(element.dataset.group!)) problems.push(`${where}：沒有箭頭`)
      if (toggle && name.getBoundingClientRect().left < toggle.getBoundingClientRect().right - 1) problems.push(`${where}：箭頭蓋到名稱`)
      for (const item of element.querySelectorAll('.group-title *, [data-folded], [data-folded] *')) {
        const inner = item.getBoundingClientRect()
        if (inner.width === 0 || item.closest('[role=slider]') !== null) continue
        if (inner.left < box.left || inner.right > box.right + 1 || inner.bottom > box.bottom + 1) {
          problems.push(`${where}：超出群組 ${item.className}`)
        }
      }
      const slider = element.querySelector<HTMLElement>('[data-folded] [role=slider]')
      if (slider?.ariaOrientation === 'horizontal' && slider.offsetWidth < box.width * 0.3) problems.push(`${where}：推桿太短 ${slider.offsetWidth}`)
    })
    return problems
  }, masterOnly)
}

for (const direction of ['vertical', 'horizontal'] as const) {
  test(`總覽為 ${direction} 時點標題_折疊成同方向的總輸出，再點一次展開`, async ({ panel, page }) => {
    await page.evaluate((to) => window.useView('overview', to), direction)
    const before = await channels(page, 'dac')
    expect(before).toEqual(['f1', 'f2', 'f3', 'f4', 'dac'])
    await title(page, 'dac').click()
    await expect.poll(() => channels(page, 'dac')).toEqual(['dac'])
    await expect(panel.slider('dac')).toHaveAttribute('aria-orientation', direction)
    await expect(arrow(page, 'dac')).toHaveAttribute('aria-expanded', 'false')
    await expect(arrow(page, 'dac')).toHaveText('4')
    expect(await foldedGroups(page)).toEqual(['dac'])
    await title(page, 'dac').click()
    await expect.poll(() => channels(page, 'dac')).toEqual(before)
    expect(await foldedGroups(page)).toEqual([])
  })
}

test('全部折疊時切換方向_每個總輸出都跟著改', async ({ page }) => {
  await fold(page, 'dac', 'win', 'vmic', 'phone')
  for (const [name, direction] of [['直向', 'vertical'], ['橫向', 'horizontal']]) {
    await page.getByRole('button', { name, exact: true }).click()
    await expect(page.locator(`.view [aria-orientation=${direction}]`)).toHaveCount(4)
  }
})

test('用鍵盤操作箭頭_切換折疊，焦點留在箭頭', async ({ page }) => {
  await arrow(page, 'win').press('Enter')
  await expect(arrow(page, 'win')).toHaveAccessibleName('螢幕：展開輸出 (4 支推桿)')
  await expect(arrow(page, 'win')).toBeFocused()
  await arrow(page, 'win').press('Space')
  await expect(arrow(page, 'win')).toHaveAttribute('aria-expanded', 'true')
})

test('折疊的群組_總輸出可以調整音量、輸入數值與靜音', async ({ panel, page }) => {
  await fold(page, 'dac')
  await panel.slider('dac').press('ArrowDown')
  await expect(panel.level('dac')).toHaveValue('-1.0')
  await panel.level('dac').fill('-7')
  await panel.level('dac').press('Enter')
  await panel.channel('dac').getByRole('button', { name: '靜音' }).click()
  // 音量在下一次更新畫面時才送出
  await expect
    .poll(async () => {
      const { db, mute } = (await panel.core()).faders.dac
      return [db, mute]
    })
    .toEqual([-7, true])
})

test('點標題上的標籤與虛擬音效_維持原本的作用，不會折疊', async ({ page }) => {
  await page.evaluate(() => window.fakeCore.setWindows(true))
  await card(page, 'ws').getByRole('img').click()
  await card(page, 'ws').getByRole('button', { name: '虛擬音效：關閉' }).click()
  await expect(page.getByRole('menu')).toBeVisible()
  expect(await foldedGroups(page)).toEqual([])
})

test('折疊一個群組_同一欄的下一個群組往上補位', async ({ page }) => {
  await chooseLayout(page, 2)
  const box = async (id: string) => (await card(page, id).boundingBox())!
  const before = await box('dac')
  await fold(page, 'dac')
  await arranged(page)
  const [dac, win, vmic] = [await box('dac'), await box('win'), await box('vmic')]
  expect(dac.height).toBeLessThan(before.height / 2)
  expect(win.x).toBeGreaterThan(dac.x + dac.width)
  expect(vmic.x).toBe(dac.x)
  expect(vmic.y - (dac.y + dac.height)).toBe(10)
  expect(vmic.y).toBeLessThan(win.y + win.height)
})

test('折疊再展開_所有群組回到原本的位置與大小', async ({ page }) => {
  const boxes = async () => {
    await arranged(page)
    return page.locator('.card').evaluateAll((all) =>
      all.map((element) => {
        const { x, y, width, height } = element.getBoundingClientRect()
        return [x, y, width, height]
      }),
    )
  }
  for (const direction of ['vertical', 'horizontal'] as const) {
    await page.evaluate((to) => window.useView('overview', to), direction)
    const before = await boxes()
    await title(page, 'win').click()
    expect(await boxes()).not.toEqual(before)
    await title(page, 'win').click()
    expect(await boxes()).toEqual(before)
  }
})

test('右鍵選單折疊其他群組_只留目前的展開；其他都折疊後改成展開全部', async ({ page }) => {
  await fold(page, 'win')
  await chooseFromMenu(page, 'win', '收合其他輸出')
  await expect.poll(() => foldedGroups(page)).toEqual(['dac', 'vmic', 'phone'])

  await title(page, 'win').click({ button: 'right' })
  await expect(page.getByRole('menuitem', { name: '收合其他輸出' })).toHaveCount(0)
  await page.getByRole('menuitem', { name: '收合輸出' }).click()
  await expect.poll(() => foldedGroups(page)).toEqual(['dac', 'win', 'vmic', 'phone'])

  await title(page, 'dac').click({ button: 'right' })
  await expect(page.getByRole('menuitem', { name: '展開輸出' })).toBeVisible()
  await page.getByRole('menuitem', { name: '展開全部輸出' }).click()
  await expect.poll(() => foldedGroups(page)).toEqual([])
})

test('單一輸出_仍顯示全部推桿，選單沒有折疊；切回總覽維持折疊', async ({ panel, page }) => {
  await fold(page, 'dac')
  await page.evaluate(() => window.useView('single'))
  await expect(page.locator('.view [data-channel]')).toHaveCount(5)
  await panel.channel('dac').locator('[data-title-text]').click({ button: 'right' })
  await expect(page.getByRole('menuitemcheckbox', { name: /隱藏輸出/ })).toBeVisible()
  await expect(page.getByRole('menuitem', { name: /收合|展開/ })).toHaveCount(0)
  await page.keyboard.press('Escape')
  await page.evaluate(() => window.useView('overview'))
  await expect.poll(() => channels(page, 'dac')).toEqual(['dac'])
})

test('折疊的總輸出過載_箭頭變紅；只有裡面的推桿過載時不變', async ({ page }) => {
  await page.evaluate(() => window.fakeCore.holdLevels({}))
  await fold(page, 'dac', 'win')
  const color = (id: string) => arrow(page, id).evaluate((element) => getComputedStyle(element).color)
  const usual = await color('win')
  await page.evaluate(() => window.fakeCore.holdLevels({ win: [0, 0], f1: [3, 3] }))
  await painted(page)
  await expect(arrow(page, 'win')).not.toHaveAttribute('data-overload')
  await page.evaluate(() => window.fakeCore.holdLevels({ win: [0.1, 0.1], f1: [3, 3] }))
  await expect.poll(() => color('win')).not.toBe(usual)
  expect(await color('dac')).toBe(usual)
})

test('折疊的群組有推桿獨奏_標題顯示 S，展開後改由推桿自己顯示', async ({ page }) => {
  await page.evaluate(() => window.panel.setSolo('f2', true))
  const mark = card(page, 'dac').locator('.group-title').getByText('S', { exact: true })
  await expect(mark).toHaveCount(0)
  await fold(page, 'dac', 'win')
  await expect(mark).toBeVisible()
  await expect(card(page, 'win').getByText('S', { exact: true })).toHaveCount(0)
})

test('點 AI 改動的項目_先展開所在的群組，再捲到那支推桿', async ({ panel, page }) => {
  await page.setViewportSize({ width: 620, height: 520 })
  await page.evaluate(() => window.fakeCore.propose())
  await page.getByRole('button', { name: '同意' }).click()
  await fold(page, 'dac', 'win', 'vmic', 'phone')
  await page.getByRole('button', { name: /虛擬麥克風/ }).last().click()
  await expect(panel.channel('ai')).toBeInViewport({ ratio: 1 })
  expect(await foldedGroups(page)).toEqual(['dac', 'win', 'phone'])
})

test('編輯折疊群組裡的推桿_先展開；編輯總輸出不用展開', async ({ panel, page }) => {
  await fold(page, 'dac', 'win')
  await page.evaluate(() => window.panel.editor.openChannel('win'))
  await expect(panel.inspector()).toBeVisible()
  expect(await foldedGroups(page)).toEqual(['dac', 'win'])
  await page.evaluate(() => window.panel.editor.openChannel('f2'))
  await expect(panel.channel('f2')).toBeVisible()
  expect(await foldedGroups(page)).toEqual(['win'])
})

test('第一個群組折疊時打開排法面板_推桿高度以展開的推桿為準', async ({ page }) => {
  await page.evaluate(() => window.useView('overview', 'vertical'))
  await fold(page, 'dac')
  await arranged(page)
  const height = await card(page, 'win').getByRole('slider').first().evaluate((slider) => slider.getBoundingClientRect().height)
  await openLayouts(page)
  await expect(page.getByRole('slider', { name: '推桿高度' })).toHaveValue(String(Math.round(height)))
})

test('排法面板開著時用鍵盤切換方向_自動高度改成新方向的實際高度', async ({ page }) => {
  await openLayouts(page)
  const slider = page.getByRole('slider', { name: '推桿高度' })
  for (const [name, target] of [['直向', '[data-strip] [role=slider]'], ['橫向', '[data-row]:not([data-master])']]) {
    await page.locator('footer').getByRole('button', { name, exact: true }).press('Enter')
    const measured = page.locator(`.view ${target}`).first()
    await expect(measured).toBeVisible()
    await arranged(page)
    const height = await measured.evaluate((element) => element.getBoundingClientRect().height)
    await expect(slider).toHaveValue(String(Math.round(height)))
  }
})

test('沒有應用程式的群組_直向並排，不會一列一組', async ({ page }) => {
  await page.evaluate(async () => {
    window.fakeCore.addManyOutputs()
    window.useView('overview', 'vertical')
    for (const { id, master } of Object.values(window.panel.snapshot.faders)) {
      if (!master) await window.fakeCore.request('fader.update', { id, hidden: true })
    }
  })
  await expect(page.locator('.view [data-channel]')).toHaveCount(12)
  const all = await page.evaluate(() => window.panel.groups.map(({ id }) => id))
  // 寬度依名稱決定，每一列至少放得下幾組
  for (const [width, least] of [[1180, 4], [620, 2]]) {
    await page.setViewportSize({ width, height: 800 })
    expect(await findProblems(page, all)).toEqual([])
    const tops = await page.locator('.card').evaluateAll((cards) => cards.map((card) => card.getBoundingClientRect().top))
    for (const row of new Set(tops)) expect(tops.filter((top) => top === row).length, `${width} ${row}`).toBeGreaterThanOrEqual(least)
  }
})

for (const language of LANGUAGES) {
  test(`折疊 ${language}_各種寬度與排法都不重疊、不超出`, async ({ page }) => {
    await page.evaluate((to) => {
      window.panel.updateSettings({ language: to })
      window.fakeCore.setWindows(true)
      window.fakeCore.addManyOutputs()
      window.panel.setSolo('w1', true)
      window.panel.chooseMenuItem('ws', 'option\nwindows/communications\nws')
    }, language)
    // 一次全部折疊，一次留下第二個與第八個
    for (const open of [[], ['dac', 'ws']]) {
      await page.evaluate((shown) => {
        const ids = window.panel.groups.map(({ id }) => id)
        window.panel.setFolded(ids, true)
        window.panel.setFolded(shown, false)
      }, open)
      for (const direction of ['vertical', 'horizontal'] as const) {
        for (const [width, layout] of [
          [400, 'flow'],
          [400, 'grid'],
          [400, 4],
          [620, 'grid'],
          [620, 4],
          [1180, 3],
          [1180, 'grid'],
          [1400, 'flow'],
        ] as const) {
          await page.setViewportSize({ width, height: 520 })
          await page.evaluate((overview) => window.useView('overview', overview), direction)
          await chooseLayout(page, layout)
          expect(await findProblems(page), `${width} ${layout} ${direction} 展開 ${open}`).toEqual([])
        }
      }
    }
    await page.setViewportSize({ width: 400, height: 520 })
    await title(page, 'ws').first().click({ button: 'right' })
    const menu = page.getByRole('menu')
    await expect(menu).toBeInViewport({ ratio: 1 })
    const cut = await menu.getByRole('menuitem').evaluateAll((items) => items.filter((item) => item.scrollWidth > item.clientWidth + 1).length)
    expect(cut).toBe(0)
  })
}
