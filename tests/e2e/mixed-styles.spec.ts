/** 單獨替某一支推桿指定樣式：指定的方式，以及同一個畫面混用時的排列與操作。 */
import type { Page } from '@playwright/test'
import { arranged, expect, painted, test, type PanelPage } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const KNOB = 'soundfader.styles/knob'
const styles = async (page: Page) =>
  page.evaluate(async () => {
    const { faders } = await window.fakeCore.request('state.get', {})
    return Object.fromEntries(Object.values(faders).flatMap(({ id, style }) => (style ? [[id, style]] : [])))
  })

const assign = (page: Page, chosen: Record<string, string | null>) =>
  page.evaluate(async (all) => {
    for (const [id, style] of Object.entries(all)) await window.fakeCore.request('fader.update', { id, style })
  }, chosen)

/** 每支推桿都完整放在群組裡、互不重疊，推桿裡的操作也不互相蓋住。 */
const problems = (page: Page) =>
  page.evaluate(() => {
    const found: string[] = []
    const overlaps = (a: DOMRect, b: DOMRect) => a.left < b.right - 1 && b.left < a.right - 1 && a.top < b.bottom - 1 && b.top < a.bottom - 1
    for (const group of document.querySelectorAll<HTMLElement>('.group')) {
      const channels = [...group.querySelectorAll<HTMLElement>('[data-channel]')]
      const inner = { left: group.getBoundingClientRect().left, right: group.getBoundingClientRect().left + group.clientWidth }
      for (const [index, channel] of channels.entries()) {
        const id = channel.dataset.channel!
        const box = channel.getBoundingClientRect()
        const face = channel.querySelector('.body > *')!.getBoundingClientRect()
        if (box.left < inner.left - 1 || (box.right > inner.right + 1 && group.scrollWidth <= group.clientWidth + 1)) found.push(`${id} 超出群組`)
        if (Math.abs(face.height - box.height) > 1 || face.width > box.width + 1) found.push(`${id} 的樣式 ${face.width}x${face.height} 和位置 ${box.width}x${box.height} 不同`)
        for (const other of channels.slice(index + 1)) {
          if (overlaps(box, other.getBoundingClientRect())) found.push(`${id} 和 ${other.dataset.channel} 重疊`)
        }
        const parts = [...channel.querySelectorAll('[role=slider], [aria-pressed], [data-title], [data-level-input]')]
          .map((part) => part.getBoundingClientRect())
          .filter(({ width }) => width > 0)
        for (const [at, part] of parts.entries()) {
          if (parts.slice(at + 1).some((next) => overlaps(part, next))) found.push(`${id} 的操作重疊`)
        }
      }
    }
    return found
  })

for (const direction of ['vertical', 'horizontal'] as const) {
  test(`${direction} 混用三種樣式_各種畫面都不重疊，每一支都能操作`, async ({ page, panel }) => {
    await assign(page, { f1: KNOB, f3: 'soundfader.styles/meter', f6: KNOB, win: KNOB, f9: KNOB })
    for (const layout of ['list', 'tabs', 'flow', 'grid']) {
      await page.evaluate(([to, turned]) => window.useLayout(to, { direction: turned }), [layout, direction] as const)
      for (const [width, height] of [[400, 428], [620, 560], [1180, 800]]) {
        await page.setViewportSize({ width, height })
        await painted(page)
        expect(await problems(page), `${layout} ${width}`).toEqual([])
      }
    }
    await expect(panel.channel('f1').locator('.dial')).toBeVisible()
    await expect(panel.channel('f2').locator('.cap')).toBeVisible()
    await expect(panel.channel('f2').locator('.dial')).toHaveCount(0)
    if (direction === 'vertical') {
      // 旋鈕比較矮，靠下對齊
      const bottoms = await page.locator('[data-group=dac] [data-channel]').evaluateAll((all) => all.map((one) => Math.round(one.getBoundingClientRect().bottom)))
      expect(new Set(bottoms).size).toBe(1)
      const [knob, bar] = await Promise.all(['f1', 'f2'].map(async (id) => (await panel.channel(id).boundingBox())!.height))
      expect(knob).toBeLessThan(bar)
    }
    for (const id of ['f1', 'f2', 'f3', 'dac']) {
      const before = (await panel.coreLevel(id)) as number
      await panel.slider(id).press('ArrowDown')
      await expect.poll(() => panel.coreLevel(id)).toBe(before - 1)
      await panel.channel(id).getByRole('button', { name: '靜音' }).click()
      await expect.poll(async () => (await panel.core()).faders[id].mute).toBe(true)
    }
  })
}

/** 編輯側欄的樣式欄位。 */
const field = (panel: PanelPage, name = '推桿的樣式') => panel.inspector().getByRole('group', { name })
const chosen = (panel: PanelPage, name?: string) => field(panel, name).locator('[aria-pressed=true]')
const onlyThis = (panel: PanelPage) => panel.inspector().getByRole('checkbox', { name: '只改這一支' })
const clear = (panel: PanelPage) => panel.inspector().getByRole('button', { name: /取消單獨指定/ })

/** 一組推桿上方與下方的空白：上緣最高的與下緣最低的，離放它的空間多遠。 */
const blanks = (page: Page, id: string) =>
  page.locator(`[data-channel=${id}]`).evaluate((one) => {
    const group = one.closest('.group')!
    const room = group.parentElement!.getBoundingClientRect()
    const strips = [...group.querySelectorAll('[data-channel]')].map((strip) => strip.getBoundingClientRect())
    return {
      above: Math.min(...strips.map(({ top }) => top)) - room.top,
      below: room.bottom - Math.max(...strips.map(({ bottom }) => bottom)),
    }
  })

/** 下方固定多留幾 px 給左右的捲軸。 */
const SCROLLBAR = 6

test('同一組的高度全部固定_整排上下置中，有會拉長的就靠下；清單、分頁與卡片都相同', async ({ page }) => {
  const centered = async (id: string, where: string) => {
    const { above, below } = await blanks(page, id)
    expect(above, where).toBeGreaterThan(20)
    expect(Math.abs(above - below), `${where} ${above} ${below}`).toBeLessThanOrEqual(SCROLLBAR)
  }
  await page.evaluate(() => window.useStyle('knob'))
  for (const layout of ['list', 'tabs']) {
    await page.evaluate((to) => window.useLayout(to, { direction: 'vertical' }), layout)
    for (const [width, height] of [[400, 428], [1192, 961]]) {
      await page.setViewportSize({ width, height })
      await painted(page)
      await centered('f1', `${layout} ${width}`)
    }
  }
  // 只剩一支
  await page.evaluate(async () => {
    for (const id of ['f2', 'f3', 'f4', 'dac']) await window.fakeCore.request('fader.update', { id, hidden: true })
  })
  await painted(page)
  await expect(page.locator('.group [data-channel]')).toHaveCount(1)
  await centered('f1', '只有一支')
  await page.evaluate(async () => {
    for (const id of ['f2', 'f3', 'f4', 'dac']) await window.fakeCore.request('fader.update', { id, hidden: false })
  })

  // 同一列的卡片一樣高，旁邊的是直條時旋鈕那張會多出空間
  await page.evaluate(() => window.useLayout('flow', { direction: 'vertical', columns: '2' }))
  await assign(page, { f6: 'soundfader.styles/inside' })
  await arranged(page)
  expect((await blanks(page, 'f6')).above).toBeLessThan(20)
  await centered('f1', '卡片')

  await page.evaluate(() => window.useLayout('list', { direction: 'vertical' }))
  await assign(page, { f2: 'soundfader.styles/inside' })
  await painted(page)
  const [knob, bar] = await Promise.all(['f1', 'f2'].map((id) => page.locator(`[data-channel=${id}]`).boundingBox()))
  expect(knob!.y + knob!.height).toBeCloseTo(bar!.y + bar!.height, 0)
  expect(knob!.y).toBeGreaterThan(bar!.y + 20)
})

test('高度固定的放不下_從上緣開始看得到，可以捲動到最下面與最右邊', async ({ page, panel }) => {
  await page.evaluate(() => window.useStyle('knob'))
  await page.evaluate(() => window.useLayout('list', { direction: 'vertical' }))
  await page.setViewportSize({ width: 400, height: 260 })
  await painted(page)
  const { above } = await blanks(page, 'f1')
  expect(above).toBeGreaterThanOrEqual(0)
  const title = panel.channel('f1').locator('[data-title]')
  await expect(title).toBeInViewport({ ratio: 1 })
  const last = panel.channel('dac').getByRole('button', { name: '靜音' })
  await last.scrollIntoViewIfNeeded()
  await expect(last).toBeInViewport({ ratio: 1 })
})

test('在編輯側欄指定樣式_只有這一支改變，改全部推桿時不變，可以用鍵盤取消', async ({ page, panel }) => {
  await panel.startEditing()
  await panel.editChannel('f2')
  await expect(field(panel).getByRole('button')).toHaveText(['音量表在內', '分開', '音量表為主', '旋鈕'])
  await expect(chosen(panel)).toHaveText('音量表在內')
  await expect(clear(panel)).toHaveCount(0)
  await onlyThis(panel).check()
  await field(panel).getByRole('button', { name: '旋鈕' }).press('Enter')
  await expect(panel.channel('f2').locator('.dial')).toBeVisible()
  await expect(panel.channel('f1').locator('.dial')).toHaveCount(0)
  await expect(chosen(panel)).toHaveText('旋鈕')
  await expect(clear(panel)).toContainText('改回音量表在內')
  expect(await styles(page)).toEqual({ f2: KNOB })

  await page.evaluate(() => window.useStyle('meter'))
  await expect(panel.channel('f1').locator('.first')).toBeVisible()
  await expect(panel.channel('f2').locator('.dial')).toBeVisible()
  await expect(clear(panel)).toContainText('改回音量表為主')

  await clear(panel).press('Enter')
  await expect(panel.channel('f2').locator('.first')).toBeVisible()
  await expect(chosen(panel)).toHaveText('音量表為主')
  await expect(clear(panel)).toHaveCount(0)
  expect(await styles(page)).toEqual({})
})

test('沒有單獨指定時選目前用的那一種_不算指定；指定過的可以指定成和全部相同', async ({ page, panel }) => {
  await panel.startEditing()
  await panel.editChannel('f1')
  await field(panel).getByRole('button', { name: '音量表在內' }).click()
  await expect(clear(panel)).toHaveCount(0)
  expect(await styles(page)).toEqual({})
  await onlyThis(panel).check()
  await field(panel).getByRole('button', { name: '旋鈕' }).click()
  await expect(chosen(panel)).toHaveText('旋鈕')
  await field(panel).getByRole('button', { name: '音量表在內' }).click()
  await expect(clear(panel)).toBeVisible()
  expect(await styles(page)).toEqual({ f1: 'soundfader.styles/inside' })
  // 改全部推桿時，指定過的不變
  await page.evaluate(() => window.useStyle('knob'))
  await expect(panel.channel('f2').locator('.dial')).toBeVisible()
  await expect(panel.channel('f1').locator('.cap')).toBeVisible()
})

test('沒有打開「只改這一支」_同一個來源在每個輸出一起換樣式', async ({ page, panel }) => {
  await panel.startEditing()
  await panel.editChannel('f2')
  await field(panel).getByRole('button', { name: '旋鈕' }).click()
  await expect(panel.channel('f2').locator('.dial')).toBeVisible()
  expect(await styles(page)).toEqual({ f2: KNOB, f6: KNOB, f10: KNOB, f11: KNOB })
  await clear(panel).click()
  await expect(clear(panel)).toHaveCount(0)
  expect(await styles(page)).toEqual({})
})

test('總輸出也能單獨指定_標題是總輸出的樣式', async ({ page, panel }) => {
  await panel.startEditing()
  await panel.editChannel('dac')
  await field(panel, '總輸出的樣式').getByRole('button', { name: '音量表為主' }).click()
  await expect(panel.channel('dac').locator('.first')).toBeVisible()
  await expect(panel.channel('f1').locator('.first')).toHaveCount(0)
  expect(await styles(page)).toEqual({ dac: 'soundfader.styles/meter' })
})

test('指定的樣式找不到_用全部推桿的那一種顯示並說明原因，存檔內容保留，可以取消', async ({ page, panel }) => {
  await assign(page, { f1: 'com.example.gone/neon' })
  await page.evaluate(() => window.useStyle('meter'))
  await expect(panel.channel('f1').locator('.first')).toBeVisible()
  await panel.startEditing()
  await panel.editChannel('f1')
  await expect(chosen(panel)).toHaveText('音量表為主')
  await expect(panel.inspector().getByRole('status')).toHaveText('目前不能使用「com.example.gone/neon」，先用「音量表為主」顯示。')
  expect(await styles(page)).toEqual({ f1: 'com.example.gone/neon' })
  await clear(panel).click()
  await expect(panel.inspector().getByRole('status')).toHaveCount(0)
  expect(await styles(page)).toEqual({})
})

test('右鍵選單_不列出推桿樣式', async ({ page, panel }) => {
  for (const id of ['f1', 'dac']) {
    await panel.channel(id).click({ button: 'right' })
    await expect(page.getByRole('menuitem', { name: '編輯…' })).toBeVisible()
    await expect(page.getByRole('menu')).not.toContainText('旋鈕')
    await expect(page.getByRole('menu')).not.toContainText('樣式')
    await page.keyboard.press('Escape')
  }
})

for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
  test(`語言 ${language}_側欄的樣式欄位在寬窄視窗都放得下`, async ({ page, panel }) => {
    await assign(page, { f1: 'com.example.gone/neon', f2: KNOB })
    await page.evaluate((to) => {
      window.panel.updateSettings({ language: to })
      window.panel.editor.enter()
    }, language)
    for (const [width, height] of [[620, 428], [400, 428], [1180, 800]]) {
      await page.setViewportSize({ width, height })
      for (const id of ['f1', 'f2', 'dac']) {
        await page.evaluate((to) => window.panel.editor.select({ kind: 'channel', id: to }), id)
        const cut = await panel.inspector().evaluate((aside) =>
          [...aside.querySelectorAll<HTMLElement>('button, small')]
            .filter((one) => one.scrollWidth > one.clientWidth + 1 && one.clientWidth > 0)
            .map((one) => one.innerText),
        )
        expect(cut, `${width} ${id}`).toEqual([])
      }
    }
  })
}
