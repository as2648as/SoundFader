/** 自己畫整個主畫面的排法：資料、操作、零件、出錯與移除。內建的清單與分頁由其他既有的測試涵蓋。 */
import type { Page } from '@playwright/test'
import type { HostState, Parts } from '../../ui/layout-plugins/view.ts'
import { plainView } from '../fixtures/plain-view.ts'
import { openWithViews, stage } from './fake-views.ts'
import { arranged, expect, layoutsPopup, openLayouts, painted, recordRequests, test } from './fixtures.ts'

const bar = (page: Page, id: string) => page.locator(`[data-bar=${id}]`)
const mute = (page: Page, id: string) => page.locator(`[data-mute=${id}]`)
const notice = (page: Page, name: string) => page.getByRole('status').filter({ hasText: `「${name}」` })
const read = <K extends keyof HostState>(page: Page, key: K) =>
  page.evaluate((name) => structuredClone(window.viewHost[name]), key) as Promise<HostState[K]>

test.use({ viewport: { width: 1180, height: 800 } })

test.describe('不用 Svelte 寫的排法', () => {
  test.beforeEach(({ page }) => openWithViews(page, plainView()))

  test('調整音量與靜音_送到核心並更新自己畫的內容', async ({ panel, page }) => {
    await expect(stage(page)).toHaveAttribute('data-stage', 'external/plain')
    await expect(bar(page, 'f1')).toBeVisible()
    await bar(page, 'f1').click({ position: { x: 150, y: 10 } })
    // 0.75 是 0 dB 的位置
    await expect.poll(() => panel.coreLevel('f1')).toBeCloseTo(0, 0)
    await expect.poll(async () => (await read(page, 'faders')).f1.position).toBeCloseTo(0.75, 1)
    await mute(page, 'f1').click()
    await expect(mute(page, 'f1')).toHaveAttribute('aria-pressed', 'true')
    expect((await panel.core()).faders.f1.mute).toBe(true)
    await panel.level('f1').fill('-20')
    await panel.level('f1').press('Enter')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-20)
  })

  test('超過上限、不能操作或不存在_和內建畫面一樣不照做', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    const id = await page.evaluate(() => Object.values(window.viewHost.faders).find(({ maxDb, master }) => maxDb === 0 && !master)!.id)
    await page.evaluate((fader) => window.viewHost.setLevel(fader, 99), id)
    await expect.poll(() => panel.coreLevel(id)).toBe(0)
    const sent = await recordRequests(page)
    await page.evaluate(() => {
      const { viewHost: host } = window
      host.setLevel('f1', NaN)
      host.setLevel('nobody', -3)
      host.setMute('nobody', true)
      host.setSolo('dac', true)
      host.press('nobody')
      host.select('nobody')
      host.reorder('fader', 'f1', null)
      host.setOption('nothing', true)
      host.setOption('wide', 'yes')
      host.save('x'.repeat(20_000))
    })
    await painted(page)
    expect((await sent.jsonValue()).map(({ method }) => method)).toEqual([])
    await page.evaluate(() => window.fakeCore.setOffline(true))
    await page.evaluate(() => window.viewHost.setLevel('f1', -3))
    await painted(page)
    expect((await sent.jsonValue()).filter(({ method }) => method === 'fader.set')).toEqual([])
    expect((await read(page, 'faders')).f1.disabled).toBe(true)
  })

  test('編輯版面時_自己畫的推桿、靜音與零件都不改變聲音，離開後恢復', async ({ panel, page }) => {
    await panel.startEditing()
    const before = (await panel.core()).faders.f1
    await bar(page, 'f1').click({ position: { x: 150, y: 10 } })
    await mute(page, 'f1').click()
    await panel.level('f1').focus()
    await page.keyboard.type('-20')
    await page.keyboard.press('Enter')
    await painted(page)
    expect((await panel.core()).faders.f1).toEqual(before)
    // 軟體連線中，外觀不變成停用
    expect((await read(page, 'faders')).f1.disabled).toBe(false)
    await page.getByRole('button', { name: '完成' }).click()
    await mute(page, 'f1').click()
    await expect.poll(async () => (await panel.core()).faders.f1.mute).toBe(true)
  })

  test('換成別的預設輸出_排法讀到主要輸出與選項每一項代表的輸出', async ({ page }) => {
    expect(await read(page, 'main')).toEqual({ group: 'dac', option: null })
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await expect.poll(() => read(page, 'main')).toEqual({ group: 'ws', option: 'windows/default' })
    await page.evaluate(() => window.viewHost.run({ type: 'set', until: 'stay', items: [{ option: 'windows/default', item: 'ws2' }] }))
    await expect.poll(() => read(page, 'main')).toEqual({ group: 'ws2', option: 'windows/default' })
    const groupsOf = (id: string) => read(page, 'options').then((options) => options.find((one) => one.id === id)!.items.map(({ group }) => group))
    expect(await groupsOf('windows/default')).toEqual(['ws', 'ws2', 'ws3'])
    expect(new Set(await groupsOf('windows/spatial-ws'))).toEqual(new Set([null]))
  })

  test('音量表更新_不通知排法重畫，直接改元素', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.holdLevels(null))
    await painted(page)
    const cover = bar(page, 'f1').locator('i')
    const before = await cover.evaluate((one) => one.style.transform)
    const updates = await page.evaluate(() => window.viewUpdates)
    await expect.poll(() => cover.evaluate((one) => one.style.transform)).not.toBe(before)
    await page.waitForTimeout(300)
    expect(await page.evaluate(() => window.viewUpdates)).toBe(updates)
  })

  test('開始與停止過載_只通知一次，其他推桿不變', async ({ page }) => {
    const overload = async () => Object.values(await read(page, 'faders')).filter((one) => one.overload).map(({ id }) => id)
    const updates = await page.evaluate(() => window.viewUpdates)
    await page.evaluate(() => window.fakeCore.holdLevels({ f1: [3, -20] }))
    await expect.poll(overload).toEqual(['f1'])
    await expect(page.locator('.plain [data-channel=f1] > span').first()).toHaveCSS('color', 'rgb(255, 0, 0)')
    await page.waitForTimeout(200)
    expect(await page.evaluate(() => window.viewUpdates)).toBe(updates + 1)
    await page.evaluate(() => window.fakeCore.holdLevels({}))
    await expect.poll(overload).toEqual([])
  })

  test('只改一支推桿的音量_其他資料仍是同一個物件', async ({ page }) => {
    const same = await page.evaluate(async () => {
      const { viewHost: host, fakeCore } = window
      const [groups, pads, editing, faders] = [host.groups, host.pads, host.editing, host.faders]
      await fakeCore.request('fader.set', { id: 'f1', db: -33 })
      await new Promise(requestAnimationFrame)
      return [host.groups === groups, host.pads === pads, host.editing === editing, host.faders.f2 === faders.f2, host.faders.f1 === faders.f1]
    })
    expect(same).toEqual([true, true, true, true, false])
  })

  test('自己的選項與資料_存檔後收到新的內容', async ({ panel, page }) => {
    await page.evaluate(() => {
      window.viewHost.setOption('wide', false)
      window.viewHost.save({ pinned: ['f1'] })
    })
    await expect(page.locator('.plain')).toHaveAttribute('data-wide', 'false')
    await expect.poll(() => read(page, 'data')).toEqual({ pinned: ['f1'] })
    const { settings, layoutShared } = await panel.core()
    expect([settings.layoutOptions['external/plain'], layoutShared['external/plain']]).toEqual([{ wide: false }, { pinned: ['f1'] }])
  })

  test('選項與指令_列出可以操作的項目，執行後畫面跟著變', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    const option = async (id: string) => (await read(page, 'options')).find((one) => one.id === id)!
    const groups = await read(page, 'groups')
    const ws = groups.find(({ id }) => id === 'ws')!
    expect([ws.badges, ws.options]).toEqual([['windows/default'], ['windows/spatial-ws']])
    expect(await option('windows/default')).toMatchObject({ shortName: '預設', value: 'ws', disabled: false, targets: [], source: { name: 'Windows' } })
    expect((await option('windows/spatial-ws')).items[0]).toMatchObject({ id: 'off', off: true })
    // 畫標籤需要的內容：圖示、要不要強調，以及目前是不是關閉
    const image = { image: expect.stringMatching(/^data:image\/svg\+xml/) }
    expect(await option('windows/default')).toMatchObject({ icon: image, accent: true, off: false })
    expect(await option('windows/spatial-ws')).toMatchObject({ icon: image, accent: false, off: true })
    expect((await option('windows/output-w1')).icon).toBeNull()

    await page.evaluate(() => window.viewHost.run({ type: 'set', until: 'stay', items: [{ option: 'windows/default', item: 'ws2' }] }))
    await expect.poll(async () => (await option('windows/default')).value).toBe('ws2')
    await panel.level('f1').fill('-30')
    await panel.level('f1').press('Enter')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-30)
    await page.evaluate(() => window.viewHost.run({ type: 'set', until: 'stay', items: [{ faders: ['f1'], db: -12 }] }))
    await expect.poll(() => panel.coreLevel('f1')).toBe(-12)

    const [command] = await read(page, 'commands')
    const restart = () => page.evaluate((id) => window.viewHost.run({ type: 'command', command: id }), command.id)
    await restart()
    await expect(page.getByRole('status').filter({ hasText: `再按一次確認「${command.name}」` })).toBeVisible()
    expect(await page.evaluate(() => window.fakeCore.commands)).toEqual([])
    await restart()
    expect(await page.evaluate(() => window.fakeCore.commands)).toEqual([command.id])
    await expect(page.getByRole('status').filter({ hasText: '再按一次' })).toHaveCount(0)
  })

  test('編輯版面時折疊、換順序與存資料_都可以逐步復原', async ({ panel, page }) => {
    const step = async (run: () => void) => {
      await page.evaluate(() => window.panel.editor.startStep())
      await page.evaluate(run)
      await painted(page)
    }
    const order = async () => (await read(page, 'groups')).find(({ id }) => id === 'dac')!.faders
    const before = [await order(), (await read(page, 'groups')).map(({ id }) => id)]
    await page.evaluate(() => window.viewHost.edit())
    expect(await read(page, 'editing')).toEqual({ active: true, selected: null })
    await step(() => window.viewHost.reorder('fader', 'f3', 'f1'))
    await step(() => window.viewHost.reorder('group', 'win', 'dac'))
    await step(() => window.viewHost.fold('dac', true))
    await step(() => window.viewHost.save('mine'))
    await expect.poll(order).toEqual(['f3', 'f1', 'f2', 'f4', 'dac'])
    expect((await read(page, 'groups')).map(({ id, folded }) => [id, folded]).slice(0, 2)).toEqual([['win', false], ['dac', true]])
    expect(await read(page, 'data')).toBe('mine')
    await page.locator('[data-undo]').click()
    await expect.poll(() => read(page, 'data')).toBeNull()
    await page.locator('[data-undo]').click()
    await expect.poll(async () => (await read(page, 'groups'))[1].folded).toBe(false)
    for (let left = 2; left > 0; left--) await page.locator('[data-undo]').click()
    await expect.poll(async () => [await order(), (await read(page, 'groups')).map(({ id }) => id)]).toEqual(before)
    await expect(page.locator('[data-undo]')).toBeDisabled()
    await panel.channel('f1').click({ button: 'right' })
    await expect(page.getByRole('menu')).toBeVisible()
  })

  test('沒有自己放按鈕區與側欄_主程式放在下方與右邊', async ({ panel, page }) => {
    const boxOf = async (selector: string) => (await page.locator(selector).boundingBox())!
    await expect(panel.pad('listen')).toBeVisible()
    const [own, pads] = [await boxOf('.plain'), await boxOf('.area')]
    expect(own.y + own.height).toBeLessThanOrEqual(pads.y)
    await page.evaluate(() => window.viewHost.edit('f2'))
    await expect(panel.inspector()).toBeVisible()
    const [narrow, side] = [await boxOf('.plain'), await boxOf('aside')]
    expect(narrow.x + narrow.width).toBeLessThanOrEqual(side.x)
    expect(await read(page, 'editing')).toEqual({ active: true, selected: 'f2' })
  })
})

/** 每種零件放進自己的元素；`window.part` 記住控制它的物件。 */
const withPart = (part: keyof Parts, props: string, css = "width: '300px', height: '360px'", more = '') =>
  plainView({
    more,
    before: `
      const holder = document.createElement('div')
      holder.className = 'holder'
      Object.assign(holder.style, { ${css} })
      target.append(holder)
      window.part = host.parts.${part}(holder, ${props})`,
  })

declare global {
  interface Window {
    part: { update: (props: unknown) => void; destroy: () => void }
  }
}

test.describe('零件', () => {
  const holder = (page: Page) => page.locator('.holder')

  test('fader_完整的一支推桿，可以換方向與換成別支，移除後元素是空的', async ({ panel, page }) => {
    await openWithViews(page, withPart('fader', "{ id: 'f1' }"))
    const slider = holder(page).getByRole('slider')
    await slider.press('ArrowUp')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-11)
    await expect(slider).toHaveAttribute('aria-orientation', 'vertical')
    const { height } = (await holder(page).locator('.body').boundingBox())!
    expect(height).toBeCloseTo(360, 0)
    await page.evaluate(() => window.part.update({ id: 'f2', direction: 'horizontal' }))
    await expect(holder(page).locator('[data-channel=f2]')).toBeVisible()
    await expect(slider).toHaveAttribute('aria-orientation', 'horizontal')
    await page.evaluate(() => window.part.destroy())
    await expect(holder(page).locator('*')).toHaveCount(0)
  })

  test('group_加上外框與標題時依使用者的折疊，可以挑選推桿與固定高度', async ({ page }) => {
    await openWithViews(page, withPart('group', "{ id: 'dac', framed: true }", "width: '700px', height: '400px'"))
    const channels = holder(page).locator('[data-channel]')
    await expect(channels).toHaveCount(5)
    await holder(page).getByRole('button', { name: /收合/ }).click()
    await expect(channels).toHaveCount(1)
    await holder(page).getByRole('button', { name: /展開/ }).click()
    await expect(channels).toHaveCount(5)
    await page.evaluate(() => window.part.update({ id: 'dac', faders: ['f3', 'f1'], faderHeight: 120 }))
    await expect(channels).toHaveCount(2)
    expect(await channels.evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.channel))).toEqual(['f3', 'f1'])
    await expect(holder(page).locator('h3')).toHaveCount(0)
    await expect.poll(async () => (await holder(page).getByRole('slider').first().boundingBox())!.height).toBe(120)
  })

  test('只有總輸出的輸出_零件沒有箭頭，排法看得出不能折疊，折疊它也沒有作用', async ({ page }) => {
    await openWithViews(page, withPart('group', "{ id: 'dac', framed: true }"))
    const state = async () => {
      const { folded, foldable } = (await read(page, 'groups')).find(({ id }) => id === 'dac')!
      return [folded, foldable]
    }
    expect(await state()).toEqual([false, true])
    await page.evaluate(async () => {
      for (const id of ['f1', 'f2', 'f3', 'f4']) await window.fakeCore.request('fader.update', { id, hidden: true })
    })
    await expect(holder(page).locator('[data-channel]')).toHaveCount(1)
    await expect(holder(page).locator('[aria-expanded]')).toHaveCount(0)
    await page.evaluate(() => window.viewHost.fold('dac', false))
    await holder(page).getByRole('heading').click()
    expect(await state()).toEqual([true, false])
    expect(await page.evaluate(async () => (await window.fakeCore.request('state.get', {})).groups.dac.folded)).toBe(false)
  })

  test('title_名稱與折疊，只要選項時沒有名稱', async ({ page }) => {
    await openWithViews(page, withPart('title', "{ id: 'dac' }"))
    await holder(page).getByRole('heading', { name: 'Topping DAC' }).click()
    await expect.poll(async () => (await read(page, 'groups'))[0].folded).toBe(true)
    await page.evaluate(() => window.part.update({ id: 'dac', only: 'options' }))
    await expect(holder(page)).toHaveText('')
  })

  test('controls 的 output_可以開選單、換順序，總輸出過載時標示', async ({ panel, page }) => {
    await openWithViews(page, plainView({
      before: `
        const shelf = document.createElement('div')
        shelf.style.cssText = 'display:flex;gap:8px;height:40px;flex:none'
        target.append(shelf)
        const boxes = new Map()
        for (const { id, name } of host.groups) {
          const box = document.createElement('button')
          box.textContent = name
          boxes.set(id, box)
          host.parts.controls(box, { id, kind: 'output' })
        }`,
      update: 'for (const { id } of host.groups) shelf.append(boxes.get(id))',
    }))
    const output = (id: string) => page.locator(`[data-output=${id}]`)
    await expect(page.locator('[data-output]')).toHaveCount(4)
    await output('win').click({ button: 'right' })
    await expect(page.getByRole('menu', { name: '螢幕' })).toBeVisible()
    await page.keyboard.press('Escape')
    await page.evaluate(() => window.fakeCore.holdLevels({ dac: [3, -20], f5: [3, 3] }))
    await expect(output('dac')).toHaveAttribute('data-overload', '')
    await expect(output('win')).not.toHaveAttribute('data-overload')

    const order = async () => (await panel.core()).groupOrder
    const before = await order()
    await output('dac').press('Alt+ArrowRight')
    await painted(page)
    expect(await order()).toEqual(before)
    await panel.startEditing()
    await output('dac').press('Alt+ArrowRight')
    await expect.poll(order).toEqual(['win', 'dac', 'vmic', 'phone'])
    const [from, to] = [(await output('phone').boundingBox())!, (await output('win').boundingBox())!]
    await page.mouse.move(from.x + from.width / 2, from.y + 20)
    await page.mouse.down()
    await page.mouse.move(to.x + 4, to.y + 20, { steps: 6 })
    await expect(output('phone')).toHaveAttribute('data-dragging', '')
    await page.mouse.up()
    await expect.poll(order).toEqual(['phone', 'win', 'dac', 'vmic'])
    await expect(page.locator('[data-dragging]')).toHaveCount(0)
  })

  test('cards_依指定的位置放好幾個輸出，一律展開，按收起時告訴排法', async ({ panel, page }) => {
    await openWithViews(page, withPart('cards', `(window.cardsProps = {
      groups: ['win', 'dac'],
      layout: {
        arrange: ({ groups, gap }) => {
          let y = 0
          const boxes = {}
          for (const { id, forms } of groups) {
            const { height } = forms.rows.natural
            boxes[id] = { x: 30, y, width: 500, height, form: 'rows' }
            y += height + gap
          }
          return { height: y - gap, boxes }
        },
        look: () => ({ form: 'rows' }),
      },
      options: {},
      onclose: (id) => (document.body.dataset.closed = id),
    })`, "width: '700px', height: '420px', overflow: 'auto', flex: 'none'"))
    await page.evaluate(() => window.panel.setFolded(['dac'], true))
    await painted(page)
    // 依使用者的順序，不是寫的順序
    const cards = holder(page).locator('[data-group]')
    expect(await cards.evaluateAll((all) => all.map((one) => (one as HTMLElement).dataset.group))).toEqual(['dac', 'win'])
    await expect(holder(page).locator('[data-group=dac] [data-channel]')).toHaveCount(5)
    expect(await cards.evaluateAll((all) => all.map((one) => [(one as HTMLElement).offsetLeft, (one as HTMLElement).offsetWidth]))).toEqual([[30, 500], [30, 500]])
    await holder(page).getByRole('slider').first().press('ArrowUp')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-11)
    await holder(page).getByRole('button', { name: '螢幕：收起' }).click()
    await expect(page.locator('body')).toHaveAttribute('data-closed', 'win')
    await page.evaluate(() => {
      const { part, cardsProps } = window as unknown as { part: Window['part']; cardsProps: object }
      part.update({ ...cardsProps, groups: ['vmic'] })
    })
    await expect(cards).toHaveCount(1)
    await expect(holder(page).locator('[data-group=vmic]')).toBeVisible()
  })

  test('pads_宣告自己放時主程式不再放一份；pad 是單獨一顆', async ({ panel, page }) => {
    await openWithViews(page, withPart('pads', 'undefined', "width: '500px'", "pads: 'own',"))
    await expect(page.locator('.area')).toHaveCount(1)
    await expect(holder(page).locator('[data-pad=listen]')).toBeVisible()
    await page.reload()
    await openWithViews(page, withPart('pad', "{ id: 'micall' }", "width: '120px', height: '50px'", "pads: 'own',"))
    const pad = holder(page).locator('[data-pad]')
    await expect(pad).toHaveCount(1)
    expect(await pad.evaluate((one: HTMLElement) => [one.offsetWidth, one.offsetHeight])).toEqual([120, 50])
    await pad.click()
    await expect.poll(async () => Object.values((await panel.core()).faders).some(({ mute }) => mute)).toBe(true)
  })

  test('grip_編輯版面時才出現，拖曳與方向鍵都能換順序', async ({ panel, page }) => {
    await openWithViews(
      page,
      plainView({
        each: `
          const grip = document.createElement('div')
          Object.assign(grip.style, { position: 'relative', width: '20px', height: '34px' })
          row.prepend(grip)
          stops.push(host.parts.grip(grip, { id, direction: 'horizontal' }).destroy)`,
        // 依順序重新放
        update: 'for (const id of ids) root.append(cells.get(id).row)',
      }),
    )
    const grips = page.locator('.plain [data-grip]')
    await expect(grips).toHaveCount(0)
    await panel.startEditing()
    const order = async () => (await panel.core()).groups.dac.faders
    const grip = panel.channel('f1').locator('[data-grip]')
    await grip.press('ArrowDown')
    await expect.poll(order).toEqual(['f2', 'f1', 'f3', 'f4', 'dac'])
    const [from, to] = [(await grip.boundingBox())!, (await panel.channel('f4').boundingBox())!]
    await page.mouse.move(from.x + 5, from.y + 5)
    await page.mouse.down()
    await page.mouse.move(from.x + 5, to.y + to.height - 4, { steps: 4 })
    await page.mouse.up()
    await expect.poll(order).toEqual(['f2', 'f3', 'f4', 'f1', 'dac'])
  })

  test('controls_拖曳時標示，拖曳中不被讀回的音量拉走', async ({ panel, page }) => {
    await openWithViews(
      page,
      plainView({ each: "stops.push(host.parts.controls(bar, { id, kind: 'fader', direction: 'horizontal' }).destroy); bar.onclick = null" }),
    )
    const box = (await bar(page, 'f1').boundingBox())!
    await page.mouse.move(box.x + 100, box.y + 10)
    await page.mouse.down()
    await page.mouse.move(box.x + 130, box.y + 10, { steps: 3 })
    await expect(bar(page, 'f1')).toHaveAttribute('data-dragging', '')
    await page.mouse.up()
    await expect(bar(page, 'f1')).not.toHaveAttribute('data-dragging')
    expect(await panel.coreLevel('f1')).toBeGreaterThan(-12)
    await expect(bar(page, 'f1')).toHaveAttribute('role', 'slider')
  })

  test('workspace_側欄開在指定的元素裡', async ({ panel, page }) => {
    await openWithViews(page, withPart('workspace', 'undefined', "width: '700px', height: '300px', flex: 'none'"))
    await page.evaluate(() => window.viewHost.edit('f2'))
    await expect(holder(page).locator('aside')).toBeVisible()
    const [outer, side] = [(await holder(page).boundingBox())!, (await panel.inspector().boundingBox())!]
    expect(side.x + side.width).toBeCloseTo(outer.x + outer.width, 0)
    expect(side.y).toBeCloseTo(outer.y, 0)
  })
})

test('編輯到一半換排法_側欄正在填的內容還在', async ({ panel, page }) => {
  await openWithViews(page, plainView())
  await panel.startEditing()
  await page.getByRole('button', { name: '新增推桿' }).click()
  const name = panel.inspector().getByRole('textbox').last()
  await name.fill('Draft')
  for (const layout of ['list', 'external/plain']) {
    await page.evaluate((to) => window.useLayout(to), layout)
    await painted(page)
    await expect(name).toHaveValue('Draft')
  }
})

for (const [from, leave] of [
  ['開設定再回來', async (page: Page) => {
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await page.getByRole('button', { name: '返回' }).click()
  }],
  ['第一次開啟看完教學後', async (page: Page) => {
    await page.evaluate(() => window.fakeCore.startTour())
    await page.getByRole('button', { name: '略過' }).click()
  }],
] as const) {
  test(`${from}_主畫面沒有多出內容，側欄開在排法指定的地方`, async ({ panel, page }) => {
    await leave(page)
    await panel.startEditing()
    await page.getByRole('button', { name: '新增推桿' }).click()
    await expect(stage(page).getByRole('complementary')).toBeVisible()
    const stray = () =>
      page.locator('[data-region]').evaluate((region) => {
        const all = [region, ...region.querySelectorAll('[data-stage], [data-workspace]')]
        return all.flatMap((one) => [...one.childNodes]).flatMap((node) => (node.nodeType === Node.TEXT_NODE ? (node.textContent ?? '').trim() : ''))
          .filter(Boolean)
      })
    expect(await stray()).toEqual([])
  })
}

test.describe('從別的地方叫出來', () => {
  test('從訊息跳到推桿_先請排法顯示；做不到時改用備用的排法', async ({ panel, page }) => {
    await page.addInitScript(() => {
      window.viewHooks = {
        reveal: (id) => {
          const { dataset } = document.querySelector<HTMLElement>('.plain')!
          dataset.revealed = id
          return dataset.able !== 'false'
        },
      }
    })
    // 只畫自己的內容，沒有標示哪裡是推桿
    await openWithViews(page, plainView({ update: "for (const { row } of cells.values()) row.removeAttribute('data-channel')" }))
    await page.evaluate(() => window.fakeCore.propose())
    await page.getByRole('button', { name: '同意並套用' }).click()
    const item = page.getByRole('button', { name: '新增推桿「Chat → 虛擬麥克風」' })
    await item.click()
    await expect(page.locator('.plain')).toHaveAttribute('data-revealed', 'ai')
    await painted(page)
    await expect(stage(page)).toHaveAttribute('data-stage', 'external/plain')
    await page.locator('.plain').evaluate((one: HTMLElement) => (one.dataset.able = 'false'))
    // 這種排法不看折疊的狀態，備用的會，所以要先展開
    await page.evaluate(() => window.panel.setFolded(['vmic'], true))
    await page.getByRole('button', { name: '訊息 (1)' }).click()
    await item.click()
    await expect(stage(page)).toHaveCount(0)
    await expect(panel.channel('ai')).toBeInViewport({ ratio: 1 })
    // 只是暫時顯示，使用者選的不變；按一下就換回來
    expect((await panel.core()).settings.layout).toBe('external/plain')
    await page.keyboard.press('Escape')
    await page.locator('footer').getByRole('button', { name: 'Plain', exact: true }).click()
    await expect(stage(page)).toHaveAttribute('data-stage', 'external/plain')
  })

  test('排法自己的動作_群組的在右鍵選單，整體的在排法面板', async ({ panel, page }) => {
    await page.addInitScript(() => {
      window.viewHooks = { act: (key, id) => (document.body.dataset.acted = `${key} ${id}`) }
    })
    const actions = `actions: [{ key: 'mark', label: { en: 'Mark' }, scope: 'group' }, { key: 'tidy', label: { en: 'Tidy' }, scope: 'overview' }],`
    await openWithViews(page, plainView({ more: actions }))
    await page.evaluate(() => window.viewHost.openMenu('win', 200, 200))
    await page.getByRole('menuitem', { name: 'Mark' }).click()
    await expect(page.locator('body')).toHaveAttribute('data-acted', 'mark win')
    const popup = await openLayouts(page)
    // 推桿高度是只算位置的排法才有的
    await expect(popup.getByRole('slider', { name: '推桿高度' })).toHaveCount(0)
    await popup.getByRole('button', { name: 'Tidy' }).click()
    await expect(page.locator('body')).toHaveAttribute('data-acted', 'tidy undefined')
    await expect(panel.channel('f1')).toBeVisible()
  })

  test('排法宣告推桿自己畫_面板不列推桿樣式；沒有宣告的照樣列出', async ({ page }) => {
    await openWithViews(page, plainView({ more: "faders: 'own'," }), plainView({ id: 'shared', name: 'Shared' }))
    const popup = await openLayouts(page)
    const styles = popup.getByRole('group', { name: '推桿樣式' })
    await expect(popup.getByRole('button', { name: 'Shared', exact: true })).toBeVisible()
    await expect(styles).toHaveCount(0)
    await popup.getByRole('button', { name: 'Shared', exact: true }).click()
    await expect(styles).toBeVisible()
  })
})

test.describe('排法出錯', () => {
  const BROKEN: [when: string, view: string, trigger?: () => void][] = [
    ['放上時拋出錯誤', plainView({ id: 'broken', name: 'Broken', before: "throw new Error('測試')" })],
    ['更新時拋出錯誤', plainView({ id: 'broken', name: 'Broken', update: "if (window.viewUpdates > 0) throw new Error('測試')" }), () => void window.fakeCore.request('fader.mute', { id: 'f1', mute: true })],
    ['音量表的程式拋出錯誤', plainView({ id: 'broken', name: 'Broken', each: "stops.push(host.meter(id).watch(() => { if (window.viewBreaks) throw new Error('測試') })(bar))" }), () => {
      Object.assign(window, { viewBreaks: true })
      window.fakeCore.holdLevels(null)
    }],
    ['自己回報錯誤', plainView({ id: 'broken', name: 'Broken', before: "window.viewFails = () => onerror(new Error('測試'))" }), () => (window as unknown as { viewFails: () => void }).viewFails()],
  ]
  for (const [when, view, trigger] of BROKEN) {
    test(`${when}_提示一次並改用備用的畫面，仍能調音量與換排法`, async ({ panel, page }) => {
      await openWithViews(page, view, plainView())
      if (trigger) await page.evaluate(trigger)
      await expect(notice(page, 'Broken')).toBeVisible()
      await expect(stage(page)).toHaveCount(0)
      await arranged(page)
      await panel.slider('f1').press('ArrowUp')
      await expect.poll(() => panel.coreLevel('f1')).toBe(-11)
      expect((await panel.core()).settings.layout).toBe('external/broken')
      await openLayouts(page)
      await layoutsPopup(page).getByRole('button', { name: 'Plain', exact: true }).click()
      await expect(stage(page)).toHaveAttribute('data-stage', 'external/plain')
      await expect(bar(page, 'f1')).toBeVisible()
    })
  }

  test('移除時拋出錯誤_照樣換掉，不留下東西', async ({ page }) => {
    await page.addInitScript(() => {
      window.viewHooks = { unmount: () => { throw new Error('測試') } } as object
    })
    await openWithViews(page, plainView())
    await page.evaluate(() => window.panel.updateSettings({ layout: 'soundfader.layouts/flow' }))
    await expect(page.locator('.card').first()).toBeVisible()
    await expect(page.locator('.plain')).toHaveCount(0)
  })

  test('內建排法不能載入時的清單_用備用的畫面，仍能調音量與切換總覽', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.breakModules('soundfader.layouts'))
    await arranged(page)
    await expect(stage(page)).toHaveCount(0)
    await panel.slider('f1').press('ArrowUp')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-11)
    await page.getByRole('button', { name: '橫向' }).click()
    await expect(panel.slider('f1')).toHaveAttribute('aria-orientation', 'horizontal')
    await page.evaluate(() => window.fakeCore.request('plugin.enable', { id: 'soundfader.layouts' }))
    await expect(stage(page)).toHaveAttribute('data-stage', 'soundfader.layouts/list')
  })
})

test.describe('移除之後', () => {
  test('按住的推桿與按鈕_換排法時放開，之後的操作沒有作用', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.addTalkPad())
    await openWithViews(page, plainView())
    await page.evaluate(() => window.fakeCore.addTalkPad())
    const sent = await recordRequests(page)
    await page.evaluate(() => {
      window.viewHost.hold('f1', true)
      window.viewHost.press('talk')
      window.useView('single')
    })
    await expect(stage(page)).toHaveAttribute('data-stage', 'soundfader.layouts/list')
    const relevant = async () =>
      (await sent.jsonValue()).filter(({ method }) => /^(fader|pad)\./.test(method)).map(({ method, params }) => [method, params])
    expect(await relevant()).toEqual([
      ['fader.hold', { id: 'f1', held: true }],
      ['pad.press', { id: 'talk' }],
      ['fader.hold', { id: 'f1', held: false }],
      ['pad.release', { id: 'talk' }],
    ])
    await page.evaluate(() => {
      window.viewHost.setLevel('f1', 0)
      window.viewHost.setMute('f1', true)
    })
    await painted(page)
    expect(await relevant()).toHaveLength(4)
    expect(await panel.coreLevel('f1')).toBe(-12)
  })

  test('用觸控按住按鈕時換排法_按鈕會放開', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.addTalkPad())
    const sent = await recordRequests(page)
    const box = (await panel.pad('talk').boundingBox())!
    // 觸控不會取得焦點，所以移除時沒有失去焦點的事件
    const touch = await page.context().newCDPSession(page)
    await touch.send('Input.dispatchTouchEvent', { type: 'touchStart', touchPoints: [{ x: box.x + 5, y: box.y + 5 }] })
    const pads = async () => (await sent.jsonValue()).map(({ method }) => method).filter((method) => method.startsWith('pad.'))
    await expect.poll(pads).toEqual(['pad.press'])
    await page.evaluate(() => window.useView('overview'))
    await expect.poll(pads).toEqual(['pad.press', 'pad.release'])
    await touch.send('Input.dispatchTouchEvent', { type: 'touchEnd', touchPoints: [] })
  })

  test('反覆切換 100 次_監聽、元素與音量表的數量都不增加', async ({ page }) => {
    test.setTimeout(120_000)
    // 移除時什麼都不清除的排法，由主程式收尾
    await openWithViews(page, plainView({ careless: true, each: "host.parts.fader(row, { id }); host.meter(id).animate(() => {})(bar)" }))
    const session = await page.context().newCDPSession(page)
    await session.send('Performance.enable')
    const switches = (times: number) =>
      page.evaluate(async (count) => {
        const settled = async () => {
          for (let frame = 0; frame < 2; frame++) await new Promise(requestAnimationFrame)
        }
        for (let index = 0; index < count; index++) {
          for (const layout of ['soundfader.layouts/list', 'external/plain']) {
            window.panel.updateSettings({ layout })
            await settled()
          }
        }
      }, times)
    const counts = async () => {
      // 記憶體回收後才看得出有沒有留下
      for (let round = 0; round < 3; round++) await session.send('HeapProfiler.collectGarbage')
      const { metrics } = await session.send('Performance.getMetrics')
      const metric = (name: string) => metrics.find((one) => one.name === name)!.value
      return {
        meters: await page.evaluate(() => window.panel.meters.watching),
        listeners: metric('JSEventListeners'),
        nodes: metric('Nodes'),
        sheets: await page.evaluate(() => document.adoptedStyleSheets.length),
      }
    }
    await switches(5)
    const before = await counts()
    await switches(100)
    const after = await counts()
    expect(after.meters).toBe(before.meters)
    expect(after.sheets).toBe(before.sheets)
    expect(after.listeners).toBeLessThanOrEqual(before.listeners)
    expect(after.nodes).toBeLessThanOrEqual(before.nodes + 20)
  })
})
