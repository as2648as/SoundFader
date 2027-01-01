/** 系統匣的小面板：預覽頁加上 ?flyout，主程式的部分 (視窗位置、叫出主視窗) 由 window.flyout 記下要求。 */
import type { Page } from '@playwright/test'
import { pathToFileURL } from 'node:url'
import { PREVIEW_FILE } from '../../scripts/build-preview.ts'
import { expect, painted, test } from './fixtures.ts'

const LAYOUT = 'soundfader.layouts/flyout'
const HEIGHT = 620

test.use({ viewport: { width: 400, height: HEIGHT } })

/** 只有 Windows：喇叭是預設輸出，有 Chrome 與 Spotify；耳機有 Discord；第三個輸出沒有程式在播放。 */
async function open(page: Page, { top = false } = {}) {
  await page.goto(`${pathToFileURL(PREVIEW_FILE)}?flyout${top ? '=top' : ''}`)
  await box(page).waitFor()
  await page.evaluate(async () => {
    window.fakeCore.setWindows(true)
    await window.fakeCore.request('plugin.disable', { id: 'matrix' })
  })
  await expect(outputs(page)).toHaveCount(2)
  await painted(page)
}

const box = (page: Page) => page.locator('[data-flyout]')
const outputs = (page: Page) => page.locator('[data-flyout] section[data-group]')
const output = (page: Page, id: string) => page.locator(`section[data-group=${id}]`)
const faders = (page: Page, id: string) => output(page, id).locator('[data-channel]')
const arrow = (page: Page, id: string) => output(page, id).locator('.fold')
const menu = (page: Page) => page.locator('[data-popup] [role=menu]')
const state = (page: Page) => page.evaluate(() => window.fakeCore.request('state.get', {}))
/** 對主程式的要求；`what` 是其中一種。 */
const asked = (page: Page, what: string) =>
  page.evaluate((kind) => window.flyout.filter(([one]) => one === kind).map(([, ...rest]) => rest), what)
const covered = async (page: Page) => (await asked(page, 'cover')).at(-1)?.[0]
/** 每一支推桿的操作區、數值與靜音鈕的左右位置。 */
const columns = (page: Page): Promise<Record<string, number[][]>> =>
  page.locator('[data-channel]').evaluateAll((all) =>
    Object.fromEntries(
      all.map((one) => [
        (one as HTMLElement).dataset.channel,
        [one.querySelector('[role=slider]')!, one.querySelector('[data-level-input]')!, [...one.querySelectorAll('[aria-pressed]')].at(-1)!].map((part) => {
          const { left, right } = part.getBoundingClientRect()
          return [Math.round(left), Math.round(right)]
        }),
      ]),
    ),
  )

test('打開_主要輸出在最上面，其他輸出有程式在播放才列出；外框照內容的高度並貼在下緣', async ({ page }) => {
  await open(page)
  await expect(outputs(page).nth(0)).toHaveAttribute('data-group', 'ws')
  expect(await faders(page, 'ws').evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.channel))).toEqual(['ws', 'w1', 'w2'])
  expect(await faders(page, 'ws2').evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.channel))).toEqual(['ws2', 'w5'])
  const { y, height } = (await box(page).boundingBox())!
  expect(height).toBeLessThan(HEIGHT - 100)
  expect(y + height).toBe(HEIGHT)
  expect(await covered(page)).toBe(height)
  await expect(page.getByRole('button', { name: '開啟 SoundFader' })).toBeInViewport({ ratio: 1 })

  // 總輸出的推桿內縮一點，數值與按鈕仍對齊
  const lines = Object.values(await columns(page))
  for (const at of [1, 2]) expect(new Set(lines.map((line) => line[at][1])).size, `第 ${at} 欄的右緣`).toBe(1)

  await open(page, { top: true })
  expect((await box(page).boundingBox())!.y).toBe(0)
})

test('收合_只收起程式並記住，推桿的長度與位置不變，主畫面的折疊不變', async ({ page }) => {
  await open(page)
  const before = await columns(page)
  const folded = (await state(page)).groups.ws.folded
  await arrow(page, 'ws').click()
  await expect(faders(page, 'ws')).toHaveCount(1)
  await expect(arrow(page, 'ws')).toHaveText('2')
  await expect(arrow(page, 'ws')).toHaveAttribute('aria-expanded', 'false')
  const after = await columns(page)
  for (const [id, line] of Object.entries(after)) expect(line, id).toEqual(before[id])
  const saved = await state(page)
  expect(saved.flyout.layoutShared[LAYOUT]).toEqual({ version: 1, folded: ['ws'] })
  expect(saved.layoutShared).toEqual({})
  expect(saved.groups.ws.folded).toBe(folded)
  await expect.poll(() => covered(page)).toBe((await box(page).boundingBox())!.height)
  await arrow(page, 'ws').click()
  await expect(faders(page, 'ws')).toHaveCount(3)
})

test('收合的程式有獨奏_標題標示 S', async ({ page }) => {
  await open(page)
  await arrow(page, 'ws').click()
  await expect(output(page, 'ws').locator('b')).toHaveCount(0)
  await page.evaluate(() => window.fakeCore.request('fader.solo', { id: 'w1', solo: true }))
  await expect(output(page, 'ws').locator('b')).toHaveText('S')
})

test('輸出的圖示上下對齊；裝置中斷時變淡，和其他排法相同', async ({ page }) => {
  await open(page)
  const icons = await page.locator('[data-flyout] .name > :first-child').evaluateAll((all) => all.map((one) => one.getBoundingClientRect().left))
  expect(icons).toHaveLength(2)
  expect(icons[0]).toBe(icons[1])
  await page.evaluate(() => window.fakeCore.request('plugin.enable', { id: 'matrix' }))
  const faders = output(page, 'dac').locator('.faders')
  await expect(faders).toHaveCSS('opacity', '1')
  await page.evaluate(() => window.fakeCore.setOffline(true))
  await expect(faders).toHaveCSS('opacity', '0.45')
  await expect(output(page, 'ws').locator('.faders')).toHaveCSS('opacity', '1')
})

test('內容很多_外框停在最大高度並可以捲動，開啟主視窗的按鈕仍看得到；捲軸出現時推桿不移動', async ({ page }) => {
  await open(page)
  const before = await columns(page)
  const scroll = page.locator('[data-flyout] .outputs')
  // 測試的瀏覽器不畫捲軸，所以直接看有沒有先留位置
  expect(await scroll.evaluate((one: HTMLElement) => one.offsetWidth - one.clientWidth)).toBe(10)
  // 捲軸在右邊的 10px 裡，左右的空白一樣寬，和內容之間另有空隙
  const [left, right] = await scroll.evaluate((one: HTMLElement) => {
    const [outer, inner] = [one, one.querySelector('[data-channel]')!].map((each) => each.getBoundingClientRect())
    return [inner.left - outer.left, outer.right - inner.right]
  })
  expect(left).toBe(right)
  expect(right - 10).toBeGreaterThanOrEqual(4)
  await page.evaluate(() => window.fakeCore.request('plugin.enable', { id: 'matrix' }))
  await expect.poll(async () => (await box(page).boundingBox())!.height).toBe(HEIGHT)
  expect(await scroll.evaluate((one) => one.scrollHeight > one.clientHeight)).toBe(true)
  await expect(page.getByRole('button', { name: '開啟 SoundFader' })).toBeInViewport({ ratio: 1 })
  expect((await columns(page)).w1).toEqual(before.w1)
})

test('沒有程式在播放_只列出主要輸出並說明', async ({ page }) => {
  await open(page)
  await page.evaluate(() => {
    window.fakeCore.setPlaying(['w1', 'w2', 'w5'], false)
  })
  await expect(outputs(page)).toHaveCount(1)
  await expect(page.getByText('沒有程式在播放')).toBeVisible()
  await expect(arrow(page, 'ws')).toHaveCount(0)
})

test('換主要輸出_從標題的清單選，新的移到最上面；Esc 先關清單', async ({ page }) => {
  await open(page)
  const title = output(page, 'ws').locator('button.name')
  const choices = page.getByRole('menuitemradio')
  await title.click()
  await expect(choices).toHaveText(['喇叭', '耳機', 'VBMatrix In 1'])
  await expect(choices.nth(0)).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(choices).toHaveCount(0)
  await expect(title).toBeFocused()
  expect(await asked(page, 'close')).toEqual([])
  await title.click()
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(outputs(page).nth(0)).toHaveAttribute('data-group', 'ws2')
  expect((await state(page)).flyout.main).toMatchObject({ group: 'ws2' })
  await expect(output(page, 'ws').locator('button.name')).toHaveCount(0)
})

test('開啟選單_整個視窗都看得到，Esc 先關選單再收起小面板；點外面只關選單', async ({ page }) => {
  await open(page)
  const { height } = (await box(page).boundingBox())!
  await page.locator('[data-channel=w1] [data-title]').click()
  await expect(menu(page)).toBeVisible()
  await expect.poll(() => covered(page)).toBeNull()
  await page.keyboard.press('Escape')
  await expect(menu(page)).toHaveCount(0)
  await expect.poll(() => covered(page)).toBe(height)
  expect(await asked(page, 'close')).toEqual([])
  await output(page, 'ws2').locator('.name').click({ button: 'right' })
  await expect(menu(page)).toHaveAttribute('aria-label', '耳機')
  await page.mouse.click(200, 20)
  await expect(menu(page)).toHaveCount(0)
  await page.keyboard.press('Escape')
  expect(await asked(page, 'close')).toHaveLength(1)
})

test('選單的「編輯」與底部的按鈕_都由主視窗處理，小面板不進入編輯', async ({ page }) => {
  await open(page)
  await page.locator('[data-channel=w1] [data-title]').click()
  await menu(page).getByRole('menuitem', { name: '編輯…' }).click()
  expect(await asked(page, 'open')).toEqual([[{ type: 'edit', id: 'w1' }]])
  expect(await page.evaluate(() => window.panel.editor.active)).toBe(false)
  await page.getByRole('button', { name: '開啟 SoundFader' }).click()
  expect((await asked(page, 'open')).at(-1)?.[0] ?? null).toBeNull()
})

test('把程式的名稱拖到別的輸出_收合的也能放，換過去後在那裡播放', async ({ page }) => {
  await open(page)
  await arrow(page, 'ws2').click()
  const from = (await page.locator('[data-channel=w1] [data-title]').boundingBox())!
  const to = (await output(page, 'ws2').boundingBox())!
  await page.mouse.move(from.x + 20, from.y + 8)
  await page.mouse.down()
  await page.mouse.move(from.x + 30, from.y + 14, { steps: 3 })
  await expect(page.locator('[data-moved]')).toHaveText('Chrome')
  await expect.poll(() => covered(page)).toBeNull()
  await page.mouse.move(to.x + to.width / 2, to.y + 20, { steps: 5 })
  await expect(output(page, 'ws2')).toHaveAttribute('data-over')
  await page.mouse.up()
  await expect(arrow(page, 'ws2')).toHaveText('2')
  await expect(faders(page, 'ws')).toHaveCount(2)
})

test('調整音量與靜音_和主畫面是同一支推桿；打開後可以直接用鍵盤', async ({ page }) => {
  await open(page)
  await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')))
  const slider = faders(page, 'ws').first().getByRole('slider')
  await expect(slider).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect.poll(async () => (await state(page)).faders.ws.db).toBe(-5)
  await page.locator('[data-channel=w2]').getByRole('button', { name: '靜音' }).click()
  await expect.poll(async () => (await state(page)).faders.w2.mute).toBe(true)
})

test('換成沒有說明高度的排法_填滿最大高度，主畫面的排法不變；排不出來時用備用的並說明', async ({ page }) => {
  await page.addInitScript(() => {
    window.extraLayouts = [
      { api: 1, id: 'broken', name: { en: 'Broken' }, icon: 'M1 1h32v20H1z', mount: () => { throw new Error('壞掉') } },
    ]
  })
  await open(page)
  const main = (await state(page)).settings.layout
  await page.evaluate(() => window.panel.updateSettings({ flyout: 'soundfader.layouts/list' }))
  await expect(page.locator('.list')).toBeVisible()
  expect((await box(page).boundingBox())!.height).toBe(HEIGHT)
  expect((await state(page)).settings.layout).toBe(main)
  await page.evaluate(() => window.panel.updateSettings({ flyout: 'soundfader.layouts/broken' }))
  await expect(page.locator('.card').first()).toBeVisible()
  await expect(page.getByRole('status')).toContainText('排不出目前的畫面')
})

test('主畫面換樣式、樣式選項、排法選項與單支的樣式_小面板都不變；小面板改自己的也不影響主畫面', async ({ page }) => {
  await open(page)
  const knobs = page.locator('[data-flyout] .dial')
  const look = () => page.evaluate(() => document.querySelector('[data-flyout] .outputs')!.innerHTML.replace(/style="[^"]*"/g, ''))
  const before = await look()
  // 兩邊選同一種排法與樣式
  await page.evaluate(async () => {
    const { request } = window.fakeCore
    const update = (change: object) => request.call(window.fakeCore, 'settings.update', change)
    await update({ layout: 'soundfader.layouts/flyout', style: 'soundfader.styles/inside', styleOptions: { 'soundfader.styles/inside': { title: 'icon' } } })
    await update({ layout: 'soundfader.layouts/list', layoutOptions: { 'soundfader.layouts/list': { side: 'right' } } })
    await update({ style: 'soundfader.styles/knob' })
    await request.call(window.fakeCore, 'fader.update', { id: 'w1', style: 'soundfader.styles/knob' })
  })
  await painted(page)
  expect(await look()).toBe(before)
  await expect(knobs).toHaveCount(0)

  const main = ({ settings }: Awaited<ReturnType<typeof state>>) => [settings.layout, settings.layoutOptions, settings.style, settings.styleOptions]
  const kept = main(await state(page))
  await page.evaluate(() => {
    window.panel.look.setStyleOption('title', 'text')
    window.panel.look.chooseStyle('soundfader.styles/knob')
  })
  await expect(knobs.first()).toBeVisible()
  await page.evaluate(() => {
    window.panel.look.chooseLayout('soundfader.layouts/list')
    window.panel.look.setLayoutOption('side', 'left')
  })
  await expect(page.locator('.list')).toBeVisible()
  expect(main(await state(page))).toEqual(kept)
})

const request = (page: Page, method: string, params: object) =>
  page.evaluate(([method, params]) => window.fakeCore.request(method as 'group.update', params as never), [method, params] as const)
const use = async (page: Page, layout: string) => {
  await page.evaluate((flyout) => window.panel.updateSettings({ flyout }), `soundfader.layouts/${layout}`)
  await painted(page)
}

test('從小面板隱藏輸出與推桿_主畫面不變；選單的小字指向小面板的設定頁', async ({ page }) => {
  await open(page)
  await page.locator('[data-channel=w1] [data-title]').click()
  const hide = menu(page).getByRole('menuitemcheckbox', { name: /隱藏/ })
  await expect(hide).toContainText('可到「系統匣小面板」設定頁顯示')
  await hide.click()
  await expect(faders(page, 'ws')).toHaveCount(2)
  await output(page, 'ws2').locator('.name').click({ button: 'right' })
  await menu(page).getByRole('menuitemcheckbox', { name: /隱藏/ }).click()
  await expect(outputs(page)).toHaveCount(1)
  const { faders: all, groups } = await state(page)
  expect([all.w1.hidden, all.w1.flyout.hidden, groups.ws2.hidden, groups.ws2.flyout.hidden]).toEqual([false, true, false, true])
})

test('主畫面隱藏、收合與釘選_小面板不變，主要輸出也不變', async ({ page }) => {
  await open(page)
  await request(page, 'group.update', { id: 'ws', hidden: true, folded: true })
  await request(page, 'fader.update', { id: 'w5', hidden: true })
  await request(page, 'group.arrange', { layout: LAYOUT, shared: { version: 1, folded: ['ws2'] } })
  await painted(page)
  await expect(outputs(page).nth(0)).toHaveAttribute('data-group', 'ws')
  await expect(faders(page, 'ws')).toHaveCount(3)
  await expect(faders(page, 'ws2')).toHaveCount(2)
  expect((await state(page)).main).toMatchObject({ group: 'ws2' })
})

test('並列的排法收合輸出_只改小面板；位置與順序沿用主畫面的', async ({ page }) => {
  await open(page)
  const GRID = 'soundfader.layouts/grid'
  for (const layout of ['flow', 'grid']) {
    await use(page, layout)
    const card = page.locator('[data-card=ws]')
    await expect(card.locator('[data-channel]')).toHaveCount(4)
    await card.getByRole('heading').click({ button: 'right' })
    await menu(page).getByRole('menuitem', { name: '收合輸出' }).click()
    await expect(card.locator('[data-channel]')).toHaveCount(1)
    const saved = await state(page)
    expect([saved.groups.ws.folded, saved.groups.ws.flyout.folded], layout).toEqual([false, true])
    expect(saved.groups.ws.layoutData).toEqual({})
    await request(page, 'group.update', { id: 'ws', folded: false, screen: 'flyout' })
  }
  // 主畫面重新排列後，小面板跟著放在新的位置
  await page.setViewportSize({ width: 800, height: HEIGHT })
  await painted(page)
  const x = async () => (await page.locator('[data-card=ws]').boundingBox())!.x
  const before = await x()
  const place = (x: number, turn: number) => ({ version: 1, horizontal: { x, y: 0, turn }, vertical: { x, y: 0, turn } })
  await request(page, 'group.arrange', { layout: GRID, data: { ws: place(6, 2), ws2: place(0, 2) }, shared: { version: 1, turn: 2, reset: { vertical: 0, horizontal: 0 } } })
  await expect.poll(x).toBeGreaterThan(before + 100)
  await request(page, 'group.arrange', { layout: GRID, shared: { version: 1, turn: 3, reset: { vertical: 3, horizontal: 3 } } })
  await expect.poll(x).toBe(before)
})

test('小面板用清單釘選、收合按鈕區_主畫面那一份不變', async ({ page }) => {
  await open(page)
  await request(page, 'page.fold', { section: 'pads', folded: true })
  await use(page, 'list')
  await page.evaluate(() => window.panel.saveShared('soundfader.layouts/list', { version: 1, open: ['ws2'], folded: [] }))
  await page.evaluate(() => window.panel.fold('pads', true))
  await request(page, 'page.fold', { section: 'pads', folded: false })
  const saved = await state(page)
  expect(saved.layoutShared).toEqual({})
  expect(saved.flyout.layoutShared['soundfader.layouts/list']).toMatchObject({ open: ['ws2'] })
  expect([saved.remembered.folded, saved.remembered.flyout.folded]).toEqual([[], ['pads']])
  expect(await page.evaluate(() => window.panel.isFolded('pads'))).toBe(true)
})

test.describe('主畫面', () => {
  for (const [width, height] of [[1180, 800], [620, 520], [400, 428]] as const) {
    test(`視窗 ${width} x ${height} 也選這種排法_可以操作與編輯版面，沒有程式在播放時不是空白`, async ({ panel, page }) => {
      await page.setViewportSize({ width, height })
      await page.evaluate(() => {
        window.fakeCore.setWindows(true)
        window.useLayout('flyout')
      })
      const sections = page.locator('[data-stage] section[data-group]')
      await expect(sections.first()).toHaveAttribute('data-group', 'ws')
      await sections.first().locator('.fold').click()
      await expect(sections.first().locator('[data-channel]')).toHaveCount(1)
      await expect(page.locator('.pad').first()).toBeVisible()
      const overflow = await page.evaluate(() => document.querySelector('[data-stage] .outputs')!.scrollWidth - document.querySelector('[data-stage] .outputs')!.clientWidth)
      expect(overflow).toBe(0)
      await page.getByRole('button', { name: '編輯版面', exact: true }).click()
      await sections.first().locator('[data-title]').first().click()
      await expect(page.locator('[data-inspector] aside')).toBeVisible()
      await page.getByRole('button', { name: '完成' }).click()
      await page.evaluate(async () => {
        await window.fakeCore.request('plugin.disable', { id: 'matrix' })
        window.fakeCore.setPlaying(['w1', 'w2', 'w5'], false)
      })
      await expect(page.getByText('沒有程式在播放')).toBeVisible()
      expect((await panel.core()).settings.layout).toBe(LAYOUT)
    })
  }

  test('從小面板叫出後_進入編輯並選取那支推桿，在設定頁時也會回到主畫面', async ({ page }) => {
    await page.setViewportSize({ width: 1180, height: 800 })
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await expect(page.getByRole('tabpanel')).toBeVisible()
    await page.evaluate(() => (window.controls.opening = { type: 'edit', id: 'f2' }))
    await expect(page.locator('[data-inspector] aside')).toBeVisible()
    expect(await page.evaluate(() => window.panel.editor.selection)).toEqual({ kind: 'channel', id: 'f2' })
    expect(await page.evaluate(() => window.controls.opening)).toBeNull()
  })

  test('設定頁重新顯示從小面板隱藏的_主畫面隱藏的不列出；編輯版面中也不算一步', async ({ panel, page }) => {
    await page.setViewportSize({ width: 1180, height: 800 })
    await page.evaluate(async () => {
      await window.fakeCore.request('group.update', { id: 'dac', hidden: true, screen: 'flyout' })
      await window.fakeCore.request('fader.update', { id: 'f1', hidden: true, screen: 'flyout' })
      await window.fakeCore.request('fader.update', { id: 'f2', hidden: true })
    })
    await page.getByRole('button', { name: '編輯版面', exact: true }).click()
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await page.getByRole('tab', { name: '系統匣小面板', exact: true }).click()
    const again = page.getByRole('tabpanel').getByRole('button', { name: /^重新顯示/ })
    await page.getByRole('tabpanel').getByText('已隱藏', { exact: true }).click()
    await expect(again).toHaveCount(2)
    await again.first().click()
    await expect(again).toHaveCount(1)
    await again.first().click()
    await expect(page.getByRole('tabpanel').getByText('已隱藏', { exact: true })).toHaveCount(0)
    const { groups, faders, undoSteps } = await panel.core()
    expect([groups.dac.flyout.hidden, faders.f1.flyout.hidden, faders.f2.hidden, undoSteps]).toEqual([false, false, true, 0])
  })

  test('預覽小面板_只有在這一頁時要求留著；按鈕標出開關，Esc 先收起小面板再離開設定', async ({ page }) => {
    await page.setViewportSize({ width: 1180, height: 800 })
    const kept = () => asked(page, 'keep').then((all) => all.map(([keep]) => keep))
    await page.getByRole('button', { name: '設定', exact: true }).click()
    expect(await kept()).toEqual([])
    await page.getByRole('tab', { name: '系統匣小面板', exact: true }).click()
    const preview = page.getByRole('switch', { name: '預覽小面板' })
    await expect(preview).not.toBeChecked()
    expect(await kept()).toEqual([true])
    await preview.press('Space')
    await expect(preview).toBeChecked()
    await expect(preview).toBeFocused()
    // 從別處收起，例如點系統匣的圖示
    await page.evaluate(() => (window.controls.previewing = false))
    await expect(preview).not.toBeChecked()
    await preview.click()
    await page.keyboard.press('Escape')
    await expect(preview).not.toBeChecked()
    await preview.click()
    await page.getByRole('tab', { name: '一般', exact: true }).click()
    expect(await kept()).toEqual([true, false])
    await page.getByRole('tab', { name: '系統匣小面板', exact: true }).click()
    await expect(preview).not.toBeChecked()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('tabpanel')).toHaveCount(0)
    expect(await kept()).toEqual([true, false, true, false])
  })

  test('設定頁選小面板的排法與樣式_只改小面板，620 x 520 也放得下', async ({ panel, page }) => {
    await page.setViewportSize({ width: 1180, height: 800 })
    const main = async () => {
      const { layout, layoutOptions, style, styleOptions } = (await panel.core()).settings
      return { layout, layoutOptions, style, styleOptions }
    }
    const before = await main()
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await page.getByRole('tab', { name: '系統匣小面板', exact: true }).click()
    const pane = page.getByRole('tabpanel')
    await pane.getByRole('group', { name: '排法' }).getByRole('button', { name: '分頁', exact: true }).click()
    await expect.poll(async () => (await panel.core()).settings.flyout).toBe('soundfader.layouts/tabs')
    await pane.getByRole('group', { name: '樣式' }).getByRole('button', { name: '旋鈕', exact: true }).click()
    await expect.poll(async () => (await panel.core()).settings.flyoutStyle).toBe('soundfader.styles/knob')
    // 預覽照小面板的樣式
    await expect(pane.locator('[data-channel] .dial').first()).toBeVisible()
    await page.setViewportSize({ width: 620, height: 520 })
    await painted(page)
    expect(await pane.evaluate((one) => one.scrollWidth - one.clientWidth)).toBe(0)
    expect(await main()).toEqual(before)
  })
})
