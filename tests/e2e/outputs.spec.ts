import type { Page } from '@playwright/test'
import { expect, openLayouts, painted, test } from './fixtures.ts'

const LANGUAGES = ['zh-TW', 'zh-CN', 'ja', 'en'] as const

const list = (page: Page) => page.getByRole('tablist')
const picker = (page: Page) => page.locator('[data-opens=outputs]')
const edge = (page: Page) => page.getByRole('separator', { name: '拖曳調整清單寬度，雙擊還原' })
const output = (page: Page, name: string) => page.getByRole('tab', { name, exact: true })

const addManyOutputs = (page: Page) =>
  page.evaluate(() => {
    window.fakeCore.addManyOutputs()
    window.panel.selectGroup('dac')
  })

const place = (page: Page, outputPosition: 'auto' | 'top' | 'left' | 'right') =>
  page.evaluate((to) => window.useLayout('single', { outputs: to }), outputPosition)

const width = (page: Page) => list(page).evaluate((element) => element.getBoundingClientRect().width)

const savedWidth = (page: Page) =>
  page.evaluate(async () => (await window.fakeCore.request('state.get', {})).settings.layoutOptions['soundfader.layouts/single']?.listWidth ?? 190)

/** 按住分隔線左右拖曳；回傳放開的函式。 */
async function dragEdge(page: Page, dx: number) {
  const box = (await edge(page).boundingBox())!
  await page.mouse.move(box.x, box.y + 100)
  await page.mouse.down()
  await page.mouse.move(box.x + dx, box.y + 100, { steps: 4 })
  return () => page.mouse.up()
}

/** 找出超出視窗、超出所在區塊，或跑到清單底下的內容。 */
async function findOverflow(page: Page) {
  await painted(page)
  return page.evaluate(() => {
    const problems: string[] = []
    const inside = (outer: Element, selector: string) => {
      const limit = outer.getBoundingClientRect()
      for (const element of outer.querySelectorAll(selector)) {
        const box = element.getBoundingClientRect()
        if (box.width > 0 && (box.left < limit.left - 1 || box.right > limit.right + 1)) {
          problems.push(`${element.className} ${element.textContent!.trim()}`)
        }
      }
    }
    const app = document.querySelector('.app')!
    inside(app, 'footer button, .picker button, .list, .content, [data-popup]')
    inside(document.querySelector('.content')!, '[data-channel], [data-pad]')
    const items = document.querySelector('.list')
    if (items) inside(items, '[role=tab], .name, .icon, .meter')
    const texts = '[data-popup] button, footer'
    for (const element of app.querySelectorAll(texts)) {
      if (element.scrollWidth > element.clientWidth + 1) problems.push(`文字放不下：${element.textContent!.trim()}`)
    }
    return problems
  })
}

/** 內容區或推桿區放不下，出現捲軸。 */
async function needsScroll(page: Page) {
  await painted(page)
  const areas = page.locator('main, .view, .view .group')
  return areas.evaluateAll((all) => all.some((area) => area.scrollHeight > area.clientHeight + 1))
}

test.describe('自動選用擺法', () => {
  test('視窗跨過 820px_在清單與選擇列之間切換', async ({ page }) => {
    await page.setViewportSize({ width: 820, height: 640 })
    await expect(list(page)).toBeVisible()
    await expect(picker(page)).toHaveCount(0)
    await page.setViewportSize({ width: 819, height: 640 })
    await expect(picker(page)).toBeVisible()
    await expect(list(page)).toHaveCount(0)
    await page.setViewportSize({ width: 820, height: 640 })
    await expect(list(page)).toBeVisible()
  })

  test('群組並列的排法_不顯示清單、選擇列與輸出位置', async ({ page }) => {
    await page.setViewportSize({ width: 1180, height: 700 })
    await page.getByRole('button', { name: '填滿空間' }).click()
    await expect(page.getByRole('heading', { name: 'Topping DAC' })).toBeVisible()
    await expect(list(page)).toHaveCount(0)
    const popup = await openLayouts(page)
    await expect(popup.getByRole('group', { name: '方向' })).toBeVisible()
    await expect(popup.getByRole('group', { name: '輸出位置' })).toHaveCount(0)
    await page.setViewportSize({ width: 620, height: 700 })
    await expect(picker(page)).toHaveCount(0)
  })

  test('從排法面板改成右側_清單移到內容區右邊並存檔', async ({ page }) => {
    await page.setViewportSize({ width: 620, height: 640 })
    const position = (await openLayouts(page)).getByRole('group', { name: '輸出位置' })
    await expect(position.getByRole('button', { name: '自動', exact: true })).toHaveAttribute('aria-pressed', 'true')
    await position.getByRole('button', { name: '右側', exact: true }).click()
    await expect(position.getByRole('button', { name: '右側', exact: true })).toHaveAttribute('aria-pressed', 'true')
    const left = (selector: string) => page.locator(selector).evaluate((element) => element.getBoundingClientRect().left)
    await expect(list(page)).toBeVisible()
    expect(await left('.list')).toBeGreaterThan(await left('.content'))
    const saved = await page.evaluate(async () => (await window.fakeCore.request('state.get', {})).settings)
    expect(saved.layoutOptions).toEqual({ 'soundfader.layouts/single': { outputs: 'right' } })
  })
})

test.describe('清單', () => {
  test.use({ viewport: { width: 1240, height: 860 } })

  test('兩個插件都有輸出_依插件分段；只有一個時不顯示分段標題', async ({ page }) => {
    const headings = page.locator('.list > .heading')
    await expect(list(page)).toBeVisible()
    await expect(headings).toHaveCount(0)
    await addManyOutputs(page)
    await expect(headings).toHaveText(['Matrix', 'Windows'])
    expect(await page.locator('.list .section').evaluateAll((all) => all.map((s) => s.childElementCount))).toEqual([7, 5])
  })

  test('名稱有括號_只顯示括號前，提示與無障礙名稱是完整名稱', async ({ page }) => {
    await addManyOutputs(page)
    const full = 'XV272U (NVIDIA High Definition Audio)'
    const item = output(page, full).first()
    await expect(item).toHaveText('XV272U')
    await expect(item).toHaveAttribute('title', full)
  })

  test('同一個插件有縮短後同名的輸出_清單、分頁與群組標題都顯示完整名稱', async ({ page }) => {
    const names = ['喇叭 (Realtek Audio)', '喇叭 (USB DAC)', '虛擬麥克風', '手機']
    await page.evaluate(([first, second]) => {
      window.fakeCore.setDeviceName('dac', first)
      window.fakeCore.setDeviceName('win', second)
    }, names)
    await expect(page.locator('.list .name')).toHaveText(names)
    await place(page, 'top')
    await expect(page.locator('.tabs .name')).toHaveText(names)
    await page.evaluate(() => window.useView('overview'))
    await expect(page.locator('.group-title h3 > span')).toHaveText(names)
  })

  test('按上下方向鍵_切換輸出並移動焦點，可以循環', async ({ panel, page }) => {
    await output(page, 'Topping DAC').focus()
    await page.keyboard.press('ArrowDown')
    await expect(output(page, '螢幕')).toBeFocused()
    await expect(panel.channel('f5')).toBeVisible()
    await page.keyboard.press('ArrowUp')
    await page.keyboard.press('ArrowUp')
    await expect(output(page, '手機')).toBeFocused()
    await expect(panel.channel('f11')).toBeVisible()
  })

  test('拖曳分隔線_畫面立即改變，放開才存檔', async ({ page }) => {
    const release = await dragEdge(page, 60)
    await expect.poll(() => width(page)).toBe(250)
    expect(await savedWidth(page)).toBe(190)
    await release()
    expect(await savedWidth(page)).toBe(250)
    expect(await width(page)).toBe(250)
  })

  test('拖曳超過範圍_最寬 320，太窄時只留圖示，雙擊還原', async ({ page }) => {
    await (await dragEdge(page, 500))()
    await expect.poll(() => width(page)).toBe(320)
    await (await dragEdge(page, -240))()
    await expect.poll(() => width(page)).toBe(64)
    await addManyOutputs(page)
    expect(await findOverflow(page)).toEqual([])
    await edge(page).dblclick({ position: { x: 0, y: 100 } })
    await expect.poll(() => width(page)).toBe(190)
  })

  test('清單在右側_往左拖曳與按左方向鍵都變寬', async ({ page }) => {
    await place(page, 'right')
    await (await dragEdge(page, -40))()
    await expect.poll(() => width(page)).toBe(230)
    await edge(page).press('ArrowLeft')
    await expect.poll(() => width(page)).toBe(240)
    await edge(page).press('ArrowRight')
    await expect.poll(() => savedWidth(page)).toBe(230)
  })

  test('視窗太窄只能留圖示_拖曳後仍保留原本的寬度', async ({ page }) => {
    await place(page, 'left')
    await page.setViewportSize({ width: 460, height: 640 })
    await expect.poll(() => width(page)).toBe(64)
    await (await dragEdge(page, 40))()
    await edge(page).press('ArrowRight')
    expect(await savedWidth(page)).toBe(190)
    await page.setViewportSize({ width: 900, height: 640 })
    await expect.poll(() => width(page)).toBe(190)
  })

  test('替總輸出選圖示_清單與選擇列都換成同一個', async ({ page }) => {
    const path = (element: import('@playwright/test').Locator) => element.locator('.icon path').getAttribute('d')
    const before = await path(output(page, 'Topping DAC'))
    await page.evaluate(() => window.fakeCore.setIcon('dac', 'star'))
    await expect.poll(() => path(output(page, 'Topping DAC'))).not.toBe(before)
    const star = await path(output(page, 'Topping DAC'))
    await page.setViewportSize({ width: 620, height: 640 })
    expect(await path(picker(page))).toBe(star)
  })
})

test.describe('選擇列', () => {
  test.use({ viewport: { width: 620, height: 520 } })

  const current = (page: Page) => picker(page).locator('.name')

  test('按左右箭頭_依清單的順序切換並循環', async ({ page }) => {
    await addManyOutputs(page)
    await expect(current(page)).toHaveText('Topping USB Audio Device')
    await expect(picker(page)).toContainText('Matrix')
    await expect(picker(page)).toContainText('2 / 12')
    await page.getByRole('button', { name: '下一個輸出' }).click()
    await expect(current(page)).toHaveText('XV272U (NVIDIA High Definition Audio)')
    for (let i = 0; i < 3; i++) await page.getByRole('button', { name: '上一個輸出' }).click()
    await expect(picker(page)).toContainText('12 / 12')
    await expect(picker(page)).toContainText('Windows')
  })

  test('在選擇列滾動滾輪_切換輸出；連續的滾動只算一次', async ({ page }) => {
    await picker(page).hover()
    // 同一刻送出的事件，就像觸控板滑一下
    await picker(page).evaluate((element) => {
      const options = { deltaY: 100, bubbles: true, cancelable: true }
      element.dispatchEvent(new WheelEvent('wheel', options))
      element.dispatchEvent(new WheelEvent('wheel', options))
    })
    await expect(current(page)).toHaveText('螢幕')
  })

  test('只剩一個輸出_左右箭頭不能按', async ({ page }) => {
    await page.evaluate(() => {
      for (const id of ['win', 'vmic', 'phone']) void window.panel.chooseMenuItem(id, 'hide')
    })
    for (const name of ['上一個輸出', '下一個輸出']) await expect(page.getByRole('button', { name })).toBeDisabled()
  })

  test('展開清單_方向鍵只移動焦點，按 Enter 才切換並收起', async ({ page }) => {
    await addManyOutputs(page)
    await picker(page).focus()
    await page.keyboard.press('Enter')
    await expect(output(page, 'Topping USB Audio Device')).toBeFocused()
    await page.keyboard.press('ArrowUp')
    await expect(output(page, 'ASIO4ALL v2')).toBeFocused()
    await expect(current(page)).toHaveText('Topping USB Audio Device')
    await page.keyboard.press('Enter')
    await expect(list(page)).toHaveCount(0)
    await expect(current(page)).toHaveText('ASIO4ALL v2')
    await expect(picker(page)).toBeFocused()
  })

  test('展開清單後按 Esc_收起並把焦點還給選擇列', async ({ page }) => {
    await picker(page).click()
    await expect(list(page)).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(list(page)).toHaveCount(0)
    await expect(picker(page)).toBeFocused()
  })

  test('從展開的清單開啟右鍵選單後按 Esc_焦點還給選擇列', async ({ page }) => {
    await picker(page).click()
    await output(page, '螢幕').click({ button: 'right' })
    await expect(page.getByRole('menu', { name: '螢幕' })).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('menu')).toHaveCount(0)
    await expect(picker(page)).toBeFocused()
  })

  test('點展開的清單以外_收起', async ({ page }) => {
    await picker(page).click()
    await expect(list(page)).toBeVisible()
    await page.locator('footer').click({ position: { x: 200, y: 20 } })
    await expect(list(page)).toHaveCount(0)
  })

  test('展開時視窗變寬_改用左側清單，縮回來後不再展開', async ({ page }) => {
    await picker(page).click()
    await page.setViewportSize({ width: 900, height: 520 })
    await expect(edge(page)).toBeVisible()
    await page.setViewportSize({ width: 620, height: 520 })
    await expect(picker(page)).toHaveAttribute('aria-expanded', 'false')
    await expect(list(page)).toHaveCount(0)
  })

  test('目前的輸出在清單最後_展開時捲到看得見，且不蓋住狀態列', async ({ page }) => {
    await addManyOutputs(page)
    await page.evaluate(() => window.panel.selectGroup('ws5'))
    await picker(page).click()
    await expect(page.getByRole('tab', { selected: true })).toBeInViewport({ ratio: 1 })
    const popup = (await page.locator('.popup').boundingBox())!
    const footer = (await page.locator('footer').boundingBox())!
    expect(popup.y + popup.height).toBeLessThanOrEqual(footer.y)
  })

  test('其他輸出過載_顯示紅點；切換過去後改為標示選擇列', async ({ page }) => {
    const dot = page.getByTitle('其他輸出過載')
    await page.evaluate(() => window.fakeCore.holdLevels({}))
    await expect(dot).toBeHidden()
    await page.evaluate(() => window.fakeCore.holdLevels({ f5: [3, 3] }))
    await expect(dot).toBeVisible()
    await expect(picker(page)).not.toHaveAttribute('data-overload')
    await page.getByRole('button', { name: '下一個輸出' }).click()
    await expect(picker(page)).toHaveAttribute('data-overload')
    await expect(dot).toBeHidden()
  })
})

test.describe('上方分頁', () => {
  test.use({ viewport: { width: 620, height: 520 } })

  test('放不下_還有分頁的那一側淡出，滾輪可以捲動', async ({ page }) => {
    await addManyOutputs(page)
    await place(page, 'top')
    await expect(list(page)).toHaveAttribute('data-more-right')
    await expect(list(page)).not.toHaveAttribute('data-more-left')
    await list(page).hover()
    await page.mouse.wheel(0, 5000)
    await expect(list(page)).toHaveAttribute('data-more-left')
    await expect(list(page)).not.toHaveAttribute('data-more-right')
  })

  test('切換到看不見的分頁_自動捲進畫面', async ({ page }) => {
    await addManyOutputs(page)
    await place(page, 'top')
    await expect(page.locator('[data-output=ws5]')).not.toBeInViewport()
    await page.evaluate(() => window.panel.selectGroup('ws5'))
    await expect(page.locator('[data-output=ws5]')).toBeInViewport({ ratio: 1 })
  })

  test('標題只顯示圖示_分頁沒有文字，但保留提示與無障礙名稱', async ({ page }) => {
    await place(page, 'top')
    const tab = output(page, 'Topping DAC')
    await expect(tab).toHaveText('Topping DAC')
    await expect(tab.locator('.icon')).toHaveCount(0)
    await page.evaluate(() => window.panel.updateSettings({ title: 'icon' }))
    await expect(tab.locator('.icon')).toBeVisible()
    await expect(tab).toHaveText('')
    await expect(tab).toHaveAttribute('title', 'Topping DAC')
  })
})

test.describe('放得下', () => {
  for (const [w, h] of [[620, 520], [400, 520], [620, 519], [620, 428], [400, 428]] as const) {
    test(`視窗 ${w} × ${h}_目前輸出的名稱完整顯示，推桿與按鈕都不用捲動`, async ({ page }) => {
      await page.setViewportSize({ width: w, height: h })
      await addManyOutputs(page)
      // 有選項的輸出多佔一行
      await page.evaluate(() => window.panel.selectGroup('ws'))
      expect(await needsScroll(page)).toBe(false)
      await page.evaluate(() => window.panel.selectGroup('dac'))
      expect(await needsScroll(page)).toBe(false)
      expect(await findOverflow(page)).toEqual([])
      const name = page.locator('.picker .name')
      await expect(name).toHaveText('Topping USB Audio Device')
      expect(await name.evaluate((text) => text.scrollWidth - text.clientWidth)).toBeLessThanOrEqual(1)
    })
  }

  for (const language of LANGUAGES) {
    test(`語言 ${language}_每種輸出位置與寬度都不超出`, async ({ page }) => {
      await page.evaluate((to) => window.panel.updateSettings({ language: to }), language)
      await addManyOutputs(page)
      for (const position of ['auto', 'top', 'left', 'right'] as const) {
        await place(page, position)
        for (const w of [400, 520, 620, 819, 820, 1180]) {
          await page.setViewportSize({ width: w, height: 520 })
          for (const direction of ['vertical', 'horizontal'] as const) {
            await page.evaluate((d) => window.useView('single', d), direction)
            expect(await findOverflow(page), `${position} ${w} ${direction}`).toEqual([])
          }
        }
        await page.setViewportSize({ width: 400, height: 520 })
        await page.locator('[data-opens=layout]').click()
        expect(await findOverflow(page), `${position} 說明`).toEqual([])
        await page.keyboard.press('Escape')
      }
    })
  }
})
