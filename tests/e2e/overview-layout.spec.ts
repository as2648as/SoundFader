/** 總覽的排法：選擇、排列、編輯與備援。 */
import type { Page } from '@playwright/test'
import type { LayoutPlugin } from '../../ui/layout-plugins/api.ts'
import { openWithFakes } from './fake-layouts.ts'
import { arranged, card, chooseLayout, expect, findProblems, layoutsPopup, openLayouts, overview, recordRequests, test } from './fixtures.ts'
import { openPanel } from './setup.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const grip = (page: Page, id: string) => card(page, id).locator('[data-group-grip]')
const shownOrder = (page: Page) =>
  page.locator('.card').evaluateAll((cards) => cards.map((one) => (one as HTMLElement).dataset.group!))
const openPopup = (page: Page) => openLayouts(page)

for (const [name, prepare] of [
  ['4 個輸出', () => {}],
  ['12 個輸出', () => window.fakeCore.addManyOutputs()],
  [
    '沒有應用程式',
    async () => {
      window.fakeCore.addManyOutputs()
      for (const { id, master } of Object.values(window.panel.snapshot.faders)) {
        if (!master) await window.fakeCore.request('fader.update', { id, hidden: true })
      }
    },
  ],
] as [string, () => void | Promise<void>][]) {
  test(`${name}_每種排法、方向、大小與折疊都不重疊、不被切掉`, async ({ page }) => {
    await page.evaluate(prepare)
    for (const direction of ['vertical', 'horizontal'] as const) {
      await overview(page, direction)
      for (const [width, height] of [[620, 428], [620, 520], [1180, 800]]) {
        await page.setViewportSize({ width, height })
        for (const layout of ['pack', 'fill', 'side', 'grid', 2] as const) {
          await chooseLayout(page, layout)
          for (const folded of ['none', 'some', 'all']) {
            await page.evaluate((which) => {
              const ids = window.panel.groups.map(({ id }) => id)
              const wanted = (index: number) => which === 'all' || (which === 'some' && index % 2 === 0)
              window.panel.setFolded(ids.filter((_, index) => wanted(index)), true)
              window.panel.setFolded(ids.filter((_, index) => !wanted(index)), false)
            }, folded)
            expect(await findProblems(page), `${direction} ${width} ${layout} 折疊 ${folded}`).toEqual([])
          }
        }
      }
    }
  })
}

test('獨奏按鈕_直向剛好放得下內容時完整顯示，橫向太窄或使用者關閉時不顯示', async ({ page }) => {
  await page.evaluate(() => window.fakeCore.addManyOutputs())
  await overview(page, 'vertical')
  /** 沒有顯示獨奏按鈕的推桿，不含總輸出。 */
  const without = async () => {
    await arranged(page)
    return page.locator('.card [data-channel]').evaluateAll((all) =>
      all
        .filter((one) => !one.querySelector('.body > .master') && !one.querySelector<HTMLElement>('.solo[aria-pressed]')?.offsetWidth)
        .map((one) => (one as HTMLElement).dataset.channel),
    )
  }
  for (const layout of ['pack', 'grid'] as const) {
    await chooseLayout(page, layout)
    expect(await without(), layout).toEqual([])
  }
  await overview(page, 'horizontal')
  await chooseLayout(page, 4)
  expect(await without()).toEqual([])
  await page.setViewportSize({ width: 800, height: 800 })
  expect(await without()).toContain('f1')
  await page.setViewportSize({ width: 1180, height: 800 })
  await overview(page, 'vertical')
  await page.evaluate(() => window.panel.updateSettings({ soloButton: false }))
  expect(await without()).toContain('f1')
})

test('推桿對齊改成靠右後換成橫向_群組標題置中，換回直向仍靠右', async ({ page }) => {
  await overview(page, 'vertical')
  await page.evaluate(() => window.panel.setLayoutOption('faderAlign', 'right'))
  /** 名稱左右的空位相差多少；置中時幾乎相同。 */
  const offset = () =>
    card(page, 'vmic').locator('.group-title').evaluate((title) => {
      const [box, name] = [title, title.querySelector('h3')!].map((one) => one.getBoundingClientRect())
      return Math.round(name.left - box.left - (box.right - name.right))
    })
  await arranged(page)
  const aligned = await offset()
  expect(aligned).toBeGreaterThan(40)
  await overview(page, 'horizontal')
  await arranged(page)
  expect(Math.abs(await offset())).toBeLessThan(4)
  await overview(page, 'vertical')
  await arranged(page)
  expect(await offset()).toBe(aligned)
})

test.describe('排法面板', () => {
  test.beforeEach(({ page }) => overview(page, 'vertical'))

  test('選排法與選項_馬上改變並存到設定，各種排法的選項分開記住', async ({ panel, page }) => {
    await openPopup(page)
    const popup = layoutsPopup(page)
    await expect(popup.getByRole('button', { name: '填滿空間', exact: true })).toHaveAttribute('aria-pressed', 'true')
    await popup.getByRole('button', { name: '靠左貼齊', exact: true }).click()
    await popup.getByRole('group', { name: '每列幾個輸出' }).getByRole('button', { name: '1' }).click()
    await popup.getByRole('group', { name: '對齊', exact: true }).getByRole('button', { name: '靠右' }).click()
    await arranged(page)
    const lefts = await page.locator('.card').evaluateAll((cards) => cards.map((one) => (one as HTMLElement).offsetTop))
    expect(new Set(lefts).size).toBe(4)
    await popup.getByRole('button', { name: '收合側欄', exact: true }).click()
    await expect(popup.getByRole('group', { name: '對齊', exact: true })).toHaveCount(0)
    await popup.getByRole('button', { name: '右側', exact: true }).click()
    const { layout, layoutOptions } = (await panel.core()).settings
    expect(layout).toBe('soundfader.layouts/side')
    expect(layoutOptions).toEqual(expect.objectContaining({
      'soundfader.layouts/pack': { direction: 'vertical', columns: '1', align: 'right' },
      'soundfader.layouts/side': { direction: 'vertical', side: 'right' },
    }))
  })

  for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
    test(`語言 ${language}_最小的視窗也放得下每種排法的選項`, async ({ page }) => {
      await page.setViewportSize({ width: 400, height: 428 })
      await page.evaluate((to) => window.panel.updateSettings({ language: to }), language)
      await page.locator('[data-opens=layout]').click()
      const popup = page.locator('[data-popup]')
      for (const index of [0, 1, 2, 3, 4]) {
        await popup.locator('.layouts .layout').nth(index).click()
        await expect(popup).toBeInViewport({ ratio: 1 })
        const cut = await popup.evaluate((element) =>
          [element, ...element.querySelectorAll('*')]
            .filter((one) => one.scrollWidth > one.clientWidth + 1 && one.clientWidth > 0)
            .map((one) => one.outerHTML.slice(0, 200)),
        )
        expect(cut, `第 ${index + 1} 種`).toEqual([])
      }
    })
  }
})

test.describe('換順序的排法', () => {
  const ORDER = ['dac', 'win', 'vmic', 'phone']

  test.beforeEach(async ({ panel, page }) => {
    await overview(page, 'vertical')
    await panel.startEditing()
    await arranged(page)
  })

  /** 按住標題的空白處，移到另一個群組上。 */
  async function dragOnto(page: Page, from: string, to: string) {
    const [a, b] = [(await card(page, from).boundingBox())!, (await card(page, to).boundingBox())!]
    await page.mouse.move(a.x + a.width - 20, a.y + 20)
    await page.mouse.down()
    await page.mouse.move(b.x + b.width / 2, b.y + 60, { steps: 8 })
    return { x: b.x + b.width / 2, y: b.y + 60 }
  }

  test('拖曳標題_其他群組讓位，自己跟著滑鼠；放開後只送出一次，也不會折疊', async ({ panel, page }) => {
    const sent = await recordRequests(page)
    const at = await dragOnto(page, 'vmic', 'dac')
    await arranged(page)
    expect(await shownOrder(page)).toEqual(['vmic', 'dac', 'win', 'phone'])
    const box = (await card(page, 'vmic').boundingBox())!
    expect(at.x).toBeGreaterThan(box.x)
    expect(at.x).toBeLessThan(box.x + box.width)
    expect((await panel.core()).groupOrder).toEqual(ORDER)
    await page.mouse.up()
    await expect.poll(async () => (await panel.core()).groupOrder).toEqual(['vmic', 'dac', 'win', 'phone'])
    const changes = (await sent.jsonValue()).filter(({ method }) => method.startsWith('group.'))
    expect(changes).toEqual([{ method: 'group.arrange', params: { layout: 'soundfader.layouts/fill', order: ['vmic', 'dac', 'win', 'phone'], data: {} } }])
    expect(await findProblems(page)).toEqual([])
    await expect(card(page, 'vmic')).not.toHaveAttribute('data-folded')
  })

  test('拖曳中按 Esc_回到原本的順序且仍在編輯', async ({ panel, page }) => {
    await dragOnto(page, 'phone', 'dac')
    await expect.poll(() => shownOrder(page)).toEqual(['phone', 'dac', 'win', 'vmic'])
    await page.keyboard.press('Escape')
    await page.mouse.up()
    await expect.poll(() => shownOrder(page)).toEqual(ORDER)
    expect((await panel.core()).groupOrder).toEqual(ORDER)
    await expect(page.getByRole('button', { name: '完成' })).toBeVisible()
    expect(await findProblems(page)).toEqual([])
  })

  test('在圓點按方向鍵_連續移動並保留焦點', async ({ panel, page }) => {
    await grip(page, 'dac').focus()
    await page.keyboard.press('ArrowRight')
    await page.keyboard.press('ArrowDown')
    await expect.poll(async () => (await panel.core()).groupOrder).toEqual(['win', 'vmic', 'dac', 'phone'])
    await expect(grip(page, 'dac')).toBeFocused()
    await page.keyboard.press('ArrowLeft')
    await expect.poll(async () => (await panel.core()).groupOrder).toEqual(['win', 'dac', 'vmic', 'phone'])
  })

  test('橫向拖曳後_依新順序由左到右再往下排列', async ({ panel, page }) => {
    await overview(page, 'horizontal')
    await arranged(page)
    await page.evaluate(() => window.panel.setFolded(window.panel.groups.map(({ id }) => id), true))
    await arranged(page)
    await dragOnto(page, 'phone', 'dac')
    await expect.poll(() => shownOrder(page)).toEqual(['phone', 'dac', 'win', 'vmic'])
    await page.mouse.up()
    await expect.poll(async () => (await panel.core()).groupOrder).toEqual(['phone', 'dac', 'win', 'vmic'])
    await arranged(page)
    const visual = await page.locator('.card').evaluateAll((cards) =>
      cards
        .map((element) => {
          const { x, y } = element.getBoundingClientRect()
          return { id: (element as HTMLElement).dataset.group!, x, y }
        })
        .sort((a, b) => a.y - b.y || a.x - b.x)
        .map(({ id }) => id),
    )
    expect(visual).toEqual(['phone', 'dac', 'win', 'vmic'])
  })
  test('點標題_仍然折疊；完成編輯後沒有圓點，拖曳也不換順序', async ({ panel, page }) => {
    await card(page, 'win').getByRole('heading').click()
    await expect(card(page, 'win')).toHaveAttribute('data-folded')
    await page.getByRole('button', { name: '完成' }).click()
    await expect(page.locator('[data-group-grip]')).toHaveCount(0)
    await dragOnto(page, 'vmic', 'dac')
    await page.mouse.up()
    expect((await panel.core()).groupOrder).toEqual(ORDER)
  })

  test('隱藏的群組_排在其他群組下面且不能移動，其他群組的位置不受影響', async ({ page }) => {
    const top = (id: string) => card(page, id).evaluate((one) => (one as HTMLElement).offsetTop)
    await page.evaluate(() => window.panel.editor.setHidden('dac', true))
    expect(await findProblems(page)).toEqual([])
    expect(await shownOrder(page)).toEqual(['win', 'vmic', 'phone', 'dac'])
    expect(await top('dac')).toBeGreaterThan(await top('phone'))
    await expect(grip(page, 'dac')).toHaveCount(0)
    await expect(card(page, 'dac').getByRole('button', { name: '重新顯示' })).toBeVisible()
  })
})

test('換排法時播放動畫_推桿不變形也不超出外框；減少動態時直接到定位', async ({ page }) => {
  // 視窗夠大，填滿時群組會變高也變寬
  await page.setViewportSize({ width: 1900, height: 1000 })
  await overview(page, 'vertical')
  await arranged(page)
  /** 換排法後每個畫面都量一次；回傳播放中的外框動畫數量與推桿改變過的大小。 */
  const watch = (layout: string) =>
    page.evaluate(async (to) => {
      const strips = () => new Map([...document.querySelectorAll<HTMLElement>('.view [data-strip]')].map((one) => [one.dataset.channel!, `${one.offsetWidth} ${one.offsetHeight}`]))
      window.panel.updateSettings({ layout: to })
      await new Promise((done) => requestAnimationFrame(done))
      const moving = [...document.querySelectorAll('.card')].filter((one) => one.getAnimations().length > 0).length
      const first = strips()
      const changed = new Set<string>()
      for (let frame = 0; frame < 20; frame++) {
        await new Promise((done) => requestAnimationFrame(done))
        for (const [id, size] of strips()) if (first.get(id) !== size) changed.add(id)
      }
      return { moving, changed: [...changed] }
    }, layout)
  const { moving, changed } = await watch('soundfader.layouts/pack')
  expect(moving).toBe(4)
  expect(changed).toEqual([])
  await page.emulateMedia({ reducedMotion: 'reduce' })
  expect(await watch('soundfader.layouts/fill')).toEqual({ moving: 0, changed: [] })
})

test('音量表更新與調整音量_不重新排列', async ({ panel, page }) => {
  await page.evaluate(() => window.fakeCore.addManyOutputs())
  await overview(page, 'vertical')
  await arranged(page)
  const touched = await page.evaluateHandle(() => {
    const seen: string[] = []
    const observer = new MutationObserver((records) => seen.push(...records.map(({ target }) => (target as Element).className)))
    for (const one of document.querySelectorAll('.view, .cards, .card')) observer.observe(one, { attributes: true })
    return seen
  })
  await panel.slider('f1').press('ArrowUp')
  await expect(panel.level('f1')).toHaveValue('-11.0')
  await page.waitForTimeout(500)
  // 過載時只有推桿自己變色
  expect(await touched.jsonValue()).toEqual([])
})

test.describe('主程式提供給排法的動作', () => {
  const cell = async (page: Page, id: string) =>
    page.evaluate(async (group) => (await window.fakeCore.request('state.get', {})).groups[group].layoutData['soundfader.layouts/test-cells'], id)
  const shared = (page: Page) =>
    page.evaluate(async () => (await window.fakeCore.request('state.get', {})).layoutShared['soundfader.layouts/test-cells'])
  /** 群組在內容區的位置與大小。 */
  const boxOf = (page: Page, id: string) =>
    card(page, id).evaluate((one: HTMLElement) => ({ x: one.offsetLeft, y: one.offsetTop, width: one.offsetWidth, height: one.offsetHeight }))

  test.beforeEach(async ({ panel, page }) => {
    await openWithFakes(page)
    await overview(page, 'horizontal')
    await page.evaluate(() => window.panel.updateSettings({ layout: 'soundfader.layouts/test-cells' }))
    await panel.startEditing()
    await arranged(page)
  })

  test('自由移動_依滑鼠的距離放到新位置，標出會放在哪裡，放開後只存一次', async ({ page }) => {
    // 整個群組都在畫面裡，拖曳時才不會捲動
    await page.setViewportSize({ width: 1180, height: 1500 })
    await arranged(page)
    await expect(page.locator('[data-guides]')).toBeVisible()
    const sent = await recordRequests(page)
    const before = await boxOf(page, 'win')
    expect(before).toMatchObject({ x: 0, y: 450 })
    const from = (await grip(page, 'win').boundingBox())!
    await page.mouse.move(from.x + 5, from.y + 5)
    await page.mouse.down()
    // 每列 40 + 10px；往上 2 列，途中經過其他地方
    await page.mouse.move(from.x + 300, from.y + 200, { steps: 4 })
    await page.mouse.move(from.x + 5, from.y + 5 - 96, { steps: 4 })
    await arranged(page)
    const drop = await page.locator('[data-drop]').evaluate((one: HTMLElement) => one.offsetTop)
    expect([await cell(page, 'win'), await shared(page)]).toEqual([undefined, undefined])
    await page.mouse.up()
    await expect.poll(() => cell(page, 'win')).toEqual({ x: 0, y: 7, w: 8, h: 8, vertical: false })
    expect(await shared(page)).toEqual({ latest: 'win' })
    await arranged(page)
    // 最後調整的優先，和它重疊的往下移
    expect((await boxOf(page, 'win')).y).toBe(drop)
    expect((await boxOf(page, 'dac')).y).toBeGreaterThan(drop)
    await expect(page.locator('[data-drop]')).toHaveCount(0)
    expect((await sent.jsonValue()).filter(({ method }) => method === 'group.arrange')).toHaveLength(1)
    expect(await findProblems(page)).toEqual([])
  })

  test('拖曳右下角調整大小_按 Esc 恢復，放開後存檔', async ({ page }) => {
    const { width } = await boxOf(page, 'dac')
    const drag = async () => {
      const handle = (await card(page, 'dac').locator('[data-resize]').boundingBox())!
      await page.mouse.move(handle.x + 10, handle.y + 10)
      await page.mouse.down()
      await page.mouse.move(handle.x + 10 - width / 2, handle.y + 10 - 100, { steps: 5 })
      await arranged(page)
    }
    await drag()
    expect((await boxOf(page, 'dac')).width).toBeLessThan(width * 0.6)
    await page.keyboard.press('Escape')
    await page.mouse.up()
    await arranged(page)
    expect((await boxOf(page, 'dac')).width).toBe(width)
    expect([await cell(page, 'dac'), await shared(page)]).toEqual([undefined, undefined])
    await drag()
    await page.mouse.up()
    await expect.poll(() => cell(page, 'dac')).toEqual({ x: 0, y: 0, w: 4, h: 6, vertical: false })
  })

  test('排法給的高度比內容矮_橫向在群組裡捲動，直向縮短推桿，都不會被切掉', async ({ panel, page }) => {
    const request = (vertical: boolean) =>
      page.evaluate(
        (is) => window.fakeCore.request('group.arrange', { layout: 'soundfader.layouts/test-cells', data: { dac: { x: 0, y: 0, w: 8, h: is ? 5 : 3, vertical: is } } }),
        vertical,
      )
    await request(false)
    await arranged(page)
    await panel.slider('dac').scrollIntoViewIfNeeded()
    const cardBox = (await card(page, 'dac').boundingBox())!
    const slider = (await panel.slider('dac').boundingBox())!
    expect(cardBox.height).toBe(140)
    expect(slider.y + slider.height).toBeLessThanOrEqual(cardBox.y + cardBox.height)
    await request(true)
    expect(await findProblems(page)).toEqual([])
    expect((await panel.slider('f1').boundingBox())!.height).toBeLessThan(100)
  })

  test('推桿的狀態改變_排法收到新的內容；折疊時仍列出全部，不含隱藏的', async ({ page }) => {
    const faders = () => page.evaluate(() => window.layoutInput!.groups[0].faders)
    const plain = { muted: false, soloed: false, idle: false, missing: false }
    const before = await faders()
    expect(before.map(({ id }) => id)).toEqual(['f1', 'f2', 'f3', 'f4', 'dac'])
    expect(before[4]).toEqual({ ...plain, id: 'dac', master: true })
    await page.evaluate(async () => {
      await window.fakeCore.request('fader.mute', { id: 'f1', mute: true })
      await window.fakeCore.request('fader.solo', { id: 'f2', solo: true })
    })
    const changed = [{ ...before[0], muted: true }, { ...before[1], soloed: true }]
    await expect.poll(faders).toEqual([...changed, ...before.slice(2)])
    await page.evaluate(async () => {
      await window.fakeCore.request('fader.update', { id: 'f3', hidden: true })
      window.panel.setFolded(['dac'], true)
    })
    await expect.poll(faders).toEqual([...changed, before[3], before[4]])
    expect(await page.evaluate(() => window.layoutInput!.groups[0].folded)).toBe(true)
  })

  test('折疊的群組_排法知道展開並顯示全部推桿時的大小', async ({ page }) => {
    const first = () => page.evaluate(() => window.layoutInput!.groups[0])
    const { forms, ...open } = await first()
    expect(open).not.toHaveProperty('openForms')
    await page.evaluate(() => window.panel.setFolded(['dac'], true))
    await expect.poll(async () => (await first()).folded).toBe(true)
    expect((await first()).openForms).toEqual(forms)
    expect((await first()).forms.strips!.natural.width).toBeLessThan(forms.strips!.natural.width)
  })

  test('方向鍵移動、Shift 加方向鍵調整大小_連續按都算數，焦點留在圓點', async ({ page }) => {
    await grip(page, 'phone').focus()
    for (const key of ['Shift+ArrowLeft', 'Shift+ArrowLeft', 'ArrowRight', 'ArrowDown', 'Shift+ArrowDown']) await page.keyboard.press(key)
    await expect.poll(() => cell(page, 'phone')).toEqual({ x: 1, y: 28, w: 6, h: 9, vertical: false })
    await expect(grip(page, 'phone')).toBeFocused()
  })

  test('單獨改變一個群組的方向_其他群組不變，再按一次換回來', async ({ page }) => {
    const turn = card(page, 'vmic').getByRole('button', { name: /^虛擬麥克風：方向 \(/ })
    await turn.click()
    await expect(card(page, 'vmic')).toHaveAttribute('data-form', 'strips')
    await expect(card(page, 'dac')).toHaveAttribute('data-form', 'rows')
    expect(await cell(page, 'vmic')).toMatchObject({ vertical: true })
    expect(await findProblems(page)).toEqual([])
    await turn.click()
    await expect(card(page, 'vmic')).toHaveAttribute('data-form', 'rows')
    await expect(card(page, 'vmic')).not.toHaveAttribute('data-folded')
  })

  test('重新開始_清掉這種排法存的內容；只在編輯時提供', async ({ page }) => {
    await grip(page, 'dac').press('Shift+ArrowLeft')
    await expect.poll(() => cell(page, 'dac')).toBeDefined()
    await openPopup(page)
    await page.getByRole('button', { name: '重新開始排列' }).click()
    await expect.poll(() => cell(page, 'dac')).toBeUndefined()
    expect(await shared(page)).toBeUndefined()
    await page.keyboard.press('Escape')
    await page.getByRole('button', { name: '完成' }).click()
    await openPopup(page)
    await expect(page.getByRole('button', { name: '重新開始排列' })).toHaveCount(0)
    await expect(page.locator('[data-guides], [data-resize]')).toHaveCount(0)
  })

  test('開關與數字選項_改變後重新排列；不適用推桿高度時不顯示', async ({ page }) => {
    await openPopup(page)
    await expect(page.getByRole('slider', { name: '推桿高度' })).toHaveCount(0)
    await page.getByRole('checkbox', { name: '反過來' }).check()
    await page.getByRole('slider', { name: '內縮' }).fill('40')
    await arranged(page)
    expect(await boxOf(page, 'phone')).toMatchObject({ x: 40, y: 0 })
  })

  test('用存檔的內容重新開啟_排列相同；復原成調整前的內容後回到原位', async ({ page }) => {
    const all = async () => {
      await arranged(page)
      return Promise.all(['dac', 'win', 'vmic', 'phone'].map((id) => boxOf(page, id)))
    }
    const original = await all()
    for (const key of ['ArrowUp', 'Shift+ArrowLeft']) await grip(page, 'win').press(key)
    const changed = await all()
    expect(changed).not.toEqual(original)
    const data = { win: await cell(page, 'win') }
    // 和存檔一樣轉成文字
    const saved = JSON.stringify({ layout: 'soundfader.layouts/test-cells', data, shared: await shared(page) })
    await openWithFakes(page)
    await overview(page, 'horizontal')
    await page.evaluate((change) => {
      window.panel.updateSettings({ layout: 'soundfader.layouts/test-cells' })
      window.panel.editor.enter()
      return window.fakeCore.request('group.arrange', JSON.parse(change))
    }, saved)
    expect(await all()).toEqual(changed)
    await page.evaluate(() => window.fakeCore.request('group.arrange', { layout: 'soundfader.layouts/test-cells', data: { win: null }, shared: null }))
    expect(await all()).toEqual(original)
  })

  test('存檔的內容看不懂_照樣排得出來，也不提示', async ({ page }) => {
    await page.evaluate(() =>
      window.fakeCore.request('group.arrange', { layout: 'soundfader.layouts/test-cells', data: { dac: 'x', win: { x: 1 }, vmic: [] }, shared: [7] }),
    )
    expect(await findProblems(page)).toEqual([])
    await expect(page.locator('[data-guides]')).toBeVisible()
    await expect(page.getByRole('status').filter({ hasText: '排不出' })).toHaveCount(0)
  })

  test('換成別種排法再換回來_維持使用者排的位置', async ({ page }) => {
    await grip(page, 'dac').press('Shift+ArrowLeft')
    await arranged(page)
    const before = await boxOf(page, 'dac')
    for (const layout of ['soundfader.layouts/fill', 'soundfader.layouts/test-cells']) await page.evaluate((to) => window.panel.updateSettings({ layout: to }), layout)
    await arranged(page)
    expect(await boxOf(page, 'dac')).toEqual(before)
  })
})

test.describe('排法不能用', () => {
  const choose = (page: Page, id: string) => page.evaluate((to) => window.panel.updateSettings({ layout: to }), id)
  const lefts = (page: Page) => page.locator('.card').evaluateAll((cards) => cards.map((one) => (one as HTMLElement).getBoundingClientRect().toJSON()))

  test.beforeEach(async ({ page }) => {
    await openWithFakes(page)
    await overview(page, 'vertical')
  })

  for (const [id, name] of [['soundfader.layouts/test-throws', 'Throws'], ['soundfader.layouts/test-overlaps', 'Overlaps']]) {
    test(`${name}_改用備用的排法並提示一次，設定維持原樣`, async ({ panel, page }) => {
      await page.clock.install()
      await page.evaluate(() => window.panel.showFallback())
      await arranged(page)
      const expected = await lefts(page)
      await choose(page, id)
      const notice = page.getByRole('status').filter({ hasText: `「${name}」排不出目前的畫面` })
      await expect(notice).toBeVisible()
      await arranged(page)
      expect(await lefts(page)).toEqual(expected)
      expect((await panel.core()).settings.layout).toBe(id)
      await page.clock.runFor(7000)
      await page.setViewportSize({ width: 1000, height: 800 })
      await arranged(page)
      expect(await findProblems(page)).toEqual([])
      await expect(notice).toHaveCount(0)
    })
  }

  test('算太久_之後不再執行', async ({ page }) => {
    await choose(page, 'soundfader.layouts/test-slow')
    await expect(page.getByRole('status').filter({ hasText: 'Slow' })).toBeVisible()
    for (const width of [1000, 900]) await page.setViewportSize({ width, height: 800 })
    expect(await findProblems(page)).toEqual([])
    expect(await page.evaluate(() => window.slowRuns)).toBe(1)
  })

  test('內建排法不能載入_仍能顯示與操作推桿，重新啟用後恢復原本的排法與選項', async ({ panel, page }) => {
    await chooseLayout(page, 1)
    await arranged(page)
    const expected = await lefts(page)
    await page.evaluate(() => window.fakeCore.breakModules('soundfader.layouts'))
    for (const direction of ['horizontal', 'vertical'] as const) {
      await overview(page, direction)
      for (const width of [400, 1180]) {
        await page.setViewportSize({ width, height: 800 })
        expect(await findProblems(page), `${direction} ${width}`).toEqual([])
      }
    }
    await panel.slider('f1').press('ArrowUp')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-11)
    await openPopup(page)
    const popup = layoutsPopup(page)
    await expect(popup).toContainText('目前沒有可用的排法')
    await expect(popup.locator('.layouts')).toHaveCount(0)
    await expect(popup.getByRole('group', { name: '方向' }).getByRole('button', { name: '直向' })).toHaveAttribute('aria-pressed', 'true')
    // 換順序由主程式處理，所以仍然可以用
    await panel.startEditing()
    await grip(page, 'dac').press('ArrowRight')
    await expect.poll(async () => (await panel.core()).groupOrder[1]).toBe('dac')
    await grip(page, 'dac').press('ArrowLeft')
    await page.getByRole('button', { name: '完成' }).click()

    await page.evaluate(() => window.fakeCore.request('plugin.enable', { id: 'soundfader.layouts' }))
    await arranged(page)
    expect(await lefts(page)).toEqual(expected)
  })

  test('存檔的代號不認得_用備用的排法顯示，不提示也不改設定', async ({ panel, page }) => {
    await overview(page, 'horizontal')
    await page.evaluate(() => window.panel.showFallback())
    await arranged(page)
    const expected = await lefts(page)
    await choose(page, 'com.example.removed/grid')
    await arranged(page)
    expect(await lefts(page)).toEqual(expected)
    await expect(page.getByRole('status').filter({ hasText: '排不出' })).toHaveCount(0)
    expect((await panel.core()).settings.layout).toBe('com.example.removed/grid')
  })
})

test.describe('外部插件的排法', () => {
  /** 開啟時帶著一個外部插件的排法：每個群組各佔一列。 */
  test.beforeEach(async ({ page }) => {
    await page.addInitScript(() => {
      const stack = (id: string, name: string, indent: number): LayoutPlugin => ({
        api: 1,
        id,
        name: { en: name },
        icon: 'M1 1h32v20H1z',
        options: [{ id: 'gap', name: { en: 'Gap' }, type: 'number', min: 0, max: 40, step: 10, default: 0 }],
        edit: { move: 'order' },
        arrange({ area, options, groups }) {
          let y = 0
          const boxes: ReturnType<LayoutPlugin['arrange']>['boxes'] = {}
          for (const { id: group, forms } of groups) {
            const { natural } = forms.rows!
            boxes[group] = { x: indent, y, width: area.width - indent, height: natural.height, form: 'rows' }
            y += natural.height + 10 + (options.gap as number)
          }
          return { height: y, boxes }
        },
      })
      window.externalLayouts = [stack('stack', 'Stack', 0), stack('fill', 'Fill too', 20)]
    })
    await openPanel(page)
    await page.evaluate(() => Object.assign(window.fakeCore, { chosenPlugin: 'Studio', chosenAbilities: ['layouts'] }))
  })

  const lefts = (page: Page) => page.locator('.card').evaluateAll((cards) => cards.map((one) => (one as HTMLElement).offsetLeft))

  async function openSettings(page: Page) {
    await page.locator('footer').getByRole('button', { name: '設定' }).click()
  }

  test('加入、同意、使用、停用後換回上一個還在的、再啟用仍記得選項，和內建相同代號的互不影響', async ({ panel, page }) => {
    await openSettings(page)
    await page.getByRole('tab', { name: '＋ 加入插件' }).click()
    await page.getByRole('button', { name: '＋ 加入外部插件…' }).click()
    await page.getByLabel('啟用').click()
    const dialog = page.getByRole('dialog')
    // 只有排法，沒有獨立執行的程式
    await expect(dialog).toContainText('在 SoundFader 的畫面裡執行')
    await expect(dialog).not.toContainText('獨立執行的程式')
    await dialog.getByRole('button', { name: '啟用' }).click()
    await expect(page.locator('footer').getByRole('img')).toHaveCount(1)
    await page.keyboard.press('Escape')

    await overview(page, 'horizontal')
    await openPopup(page)
    const popup = layoutsPopup(page)
    await expect(popup.locator('.layouts .layout')).toHaveText(['單一輸出', '靠左貼齊', '填滿空間', '收合側欄', '自由網格', 'Stack', 'Fill too'])
    await popup.getByRole('button', { name: 'Fill too', exact: true }).click()
    await expect.poll(() => lefts(page)).toEqual([20, 20, 20, 20])
    await popup.getByRole('button', { name: 'Stack', exact: true }).click()
    await expect.poll(() => lefts(page)).toEqual([0, 0, 0, 0])
    await popup.getByRole('slider', { name: 'Gap' }).fill('30')
    expect(await findProblems(page)).toEqual([])
    const saved = (await panel.core()).settings
    expect([saved.layout, saved.layoutOptions['external/stack']]).toEqual(['external/stack', { gap: 30 }])
    const placed = () => page.locator('.card').evaluateAll((cards) => cards.map((one) => (one as HTMLElement).offsetTop))
    const before = await placed()

    await page.evaluate(() => window.fakeCore.request('plugin.disable', { id: 'external' }))
    await arranged(page)
    await expect(popup.locator('.layouts .layout')).toHaveCount(5)
    // 上一個 `Fill too` 也不在了，所以換回更早用過的
    await expect(popup.locator('.layouts .layout[aria-pressed=true]')).toHaveText('填滿空間')
    await expect(page.locator('.card').first()).toBeVisible()
    expect((await panel.core()).settings.layout).toBe('soundfader.layouts/fill')
    await page.evaluate(() => window.fakeCore.request('plugin.enable', { id: 'external' }))
    await popup.getByRole('button', { name: 'Stack', exact: true }).click()
    await expect.poll(placed).toEqual(before)
    await expect(popup.getByRole('button', { name: 'Stack', exact: true })).toHaveAttribute('aria-pressed', 'true')
  })

  test('讓畫面停住後_總覽與設定都能用，說明是哪個插件，重新啟動或再試一次後才再載入', async ({ page }) => {
    await page.evaluate(async () => {
      await window.fakeCore.request('plugin.add', {})
      await window.fakeCore.request('plugin.enable', { id: 'external' })
      window.fakeCore.setStuck('external')
      window.useLayout('external/stack')
    })
    await expect(page.getByText('先不載入外部的排法、樣式與小工具')).toBeVisible()
    expect(await findProblems(page)).toEqual([])
    await openSettings(page)
    await page.getByRole('tab', { name: 'Studio' }).click()
    const pane = page.getByRole('tabpanel')
    await expect(pane).toContainText('畫面沒有回應')
    await pane.getByRole('button', { name: '重新啟動' }).click()
    await expect(pane).not.toContainText('畫面沒有回應')
    await page.keyboard.press('Escape')
    await expect.poll(() => lefts(page)).toEqual([0, 0, 0, 0])

    await page.evaluate(() => window.fakeCore.setStuck('external'))
    await expect.poll(() => lefts(page)).not.toEqual([0, 0, 0, 0])
    await page.getByRole('button', { name: '全部再試一次' }).click()
    await expect.poll(() => lefts(page)).toEqual([0, 0, 0, 0])
    await expect(page.getByText('先不載入外部的排法、樣式與小工具')).toHaveCount(0)
  })
})

test('橫向同群組圖示重複_窄時保留文字且約三百二十七像素時推桿夠寬', async ({ page }) => {
  await page.setViewportSize({ width: 1044, height: 800 })
  await page.evaluate(async () => {
    window.fakeCore.addManyOutputs()
    const matrix = window.panel.groups.find(({ id }) => id === 'dac')!
    await Promise.all(matrix.channels.map(({ id }) => window.fakeCore.request('fader.update', { id, icon: 'volume-high' })))
    const ids = window.panel.groups.map(({ id }) => id)
    await Promise.all(ids.slice(9).map((id) => window.fakeCore.request('group.update', { id, hidden: true })))
    window.useLayout('fill', { direction: 'horizontal' })
  })
  await arranged(page)
  const width = await card(page, 'dac').evaluate((element) => element.getBoundingClientRect().width)
  const faderWidth = await card(page, 'dac').locator('[role=slider]').first().evaluate((element) => element.getBoundingClientRect().width)
  expect(width).toBe(328)
  expect(faderWidth).toBeGreaterThanOrEqual(110)
  await expect(card(page, 'dac').locator('[data-title-text]').first()).toBeVisible()

  await page.setViewportSize({ width: 620, height: 520 })
  await page.evaluate(async () => {
    await Promise.all(window.panel.groups.map(({ id }) => window.fakeCore.request('group.update', { id, hidden: false })))
    window.panel.updateSettings({ layout: 'soundfader.layouts/pack', layoutOptions: { 'soundfader.layouts/pack': { columns: '3' } } })
  })
  await arranged(page)
  const narrowWidth = await card(page, 'dac').evaluate((element) => element.getBoundingClientRect().width)
  expect(narrowWidth).toBeLessThan(200)
  await expect(card(page, 'dac').locator('.group')).not.toHaveAttribute('data-icons-only')
  await expect(card(page, 'dac').locator('[data-title-text]').first()).toBeVisible()
})

