import type { Page } from '@playwright/test'
import { expect, outputButton, recordRequests, test, type PanelPage } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 900 } })

const place = async (panel: PanelPage, id: string) => {
  const { x, y, w, h } = (await panel.core()).pads[id]
  return [x, y, w, h]
}

const center = async (page: Page, selector: string) => {
  const box = (await page.locator(selector).boundingBox())!
  return [box.x + box.width / 2, box.y + box.height / 2] as const
}

async function drag(page: Page, from: readonly [number, number], to: readonly [number, number]) {
  await page.mouse.move(...from)
  await page.mouse.down()
  await page.mouse.move(...to, { steps: 5 })
  await page.mouse.up()
}

const cell = (x: number, y: number) => `[data-cell][aria-label$="(${x + 1}, ${y + 1})"]`

test.describe('移動與大小', () => {
  test.beforeEach(({ panel }) => panel.startEditing())

  test('拖到空格_放在那一格，而且沒有執行也沒有選取', async ({ panel, page }) => {
    const [x, y] = await center(page, '[data-pad=micall]')
    // 往下一列
    await drag(page, [x, y], [x, y + 50])
    await expect.poll(() => place(panel, 'micall')).toEqual([0, 1, 2, 1])
    await expect(panel.inspector()).toHaveCount(0)
    expect((await panel.core()).faders.f1.mute).toBe(false)
  })

  test('編輯時按按鈕或空白鍵_只選取，不執行', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.addTalkPad())
    const levels = async () => Object.values((await panel.core()).faders).map(({ mute, db }) => [mute, db])
    const before = await levels()
    for (const id of ['micall', 'talk']) {
      await panel.pad(id).click()
      await expect(panel.pad(id)).toHaveAttribute('aria-pressed', 'true')
      await page.keyboard.press('Space')
      await page.keyboard.down('Enter')
      expect(await levels()).toEqual(before)
      await page.keyboard.up('Enter')
    }
  })

  test('拖到另一顆按鈕上_對調位置', async ({ panel, page }) => {
    await drag(page, await center(page, '[data-pad=micall]'), await center(page, '[data-pad=restart]'))
    await expect.poll(() => place(panel, 'micall')).toEqual([4, 0, 2, 1])
    expect(await place(panel, 'restart')).toEqual([0, 0, 2, 1])
  })

  test('拖曳中按 Esc_放開後留在原位，也不離開編輯', async ({ panel, page }) => {
    const [x, y] = await center(page, '[data-pad=micall]')
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x, y + 50, { steps: 5 })
    await page.keyboard.press('Escape')
    await page.mouse.up()
    await expect(page.getByRole('button', { name: '完成' })).toBeVisible()
    expect(await place(panel, 'micall')).toEqual([0, 0, 2, 1])
  })

  test('拖曳右下角_碰到旁邊的按鈕就停住，往下可以變高', async ({ panel, page }) => {
    const box = (await panel.pad('micall').boundingBox())!
    const corner = [box.x + box.width - 6, box.y + box.height - 6] as const
    await drag(page, corner, [corner[0] + 200, corner[1] + 50])
    await expect.poll(() => place(panel, 'micall')).toEqual([0, 0, 2, 2])
  })

  test('選取後按方向鍵_移動一格', async ({ panel, page }) => {
    await panel.pad('micall').focus()
    await page.keyboard.press('ArrowDown')
    await expect.poll(() => place(panel, 'micall')).toEqual([0, 1, 2, 1])
    await expect(panel.pad('micall')).toBeFocused()
    await page.keyboard.press('ArrowRight')
    await expect.poll(() => place(panel, 'micall')).toEqual([1, 1, 2, 1])
  })

  test('在外觀調整大小與文字_放不下時不能再縮小', async ({ panel }) => {
    await panel.pad('micall').click()
    const inspector = panel.inspector()
    await inspector.getByRole('button', { name: '外觀' }).click()
    await inspector.getByRole('textbox', { name: '文字', exact: true }).fill('會議開始前先把麥克風全部靜音')
    await expect(inspector.getByRole('button', { name: '佔用欄數 −' })).toBeDisabled()
    // 旁邊有按鈕，不能再變寬
    await expect(inspector.getByRole('button', { name: '佔用欄數 +' })).toBeDisabled()
    await inspector.getByRole('button', { name: '佔用列數 +' }).click()
    await expect.poll(() => place(panel, 'micall')).toEqual([0, 0, 2, 2])
    await inspector.getByRole('button', { name: '粗體' }).click()
    await inspector.getByLabel('按鈕顏色').fill('#ffee00')
    await expect(panel.pad('micall')).toHaveCSS('font-weight', '700')
    // 底色很亮，文字自動改成深色
    await expect(panel.pad('micall')).toHaveCSS('color', 'rgb(16, 21, 31)')
    await inspector.getByRole('button', { name: '還原預設樣式' }).click()
    await expect(panel.pad('micall')).toHaveCSS('font-weight', '400')
    expect((await panel.core()).pads.micall.style.background).toBeNull()
  })

  test('刪除按鈕後復原_回到原位並重新選取', async ({ panel }) => {
    await panel.pad('outall').click()
    await panel.inspector().getByRole('button', { name: '刪除按鈕' }).click()
    await expect(panel.pad('outall')).toHaveCount(0)
    await panel.inspector().getByRole('button', { name: '復原' }).click()
    await expect(panel.pad('outall')).toHaveAttribute('aria-pressed', 'true')
    expect(await place(panel, 'outall')).toEqual([2, 0, 2, 1])
  })

  test('複製按鈕_文字、樣式與功能相同，放在後面的空位並選取新的那顆', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.request('pad.update', { id: 'micall', style: { bold: true } }))
    await panel.pad('micall').click()
    await panel.inspector().getByRole('button', { name: '複製按鈕' }).click()
    const copied = async () => Object.values((await panel.core()).pads).find(({ y }) => y === 1)
    // 第一列已經排滿
    await expect.poll(copied).toMatchObject({
      x: 0,
      w: 2,
      h: 1,
      text: '麥克風全部靜音',
      style: { bold: true },
      function: { type: 'set', until: 'press', items: [{ kind: 'mic', mute: true }] },
    })
    await expect(panel.pad((await copied())!.id)).toHaveAttribute('aria-pressed', 'true')
  })

  test('按鈕區沒有同樣大小的空位_不能複製並說明原因', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.request('pad.add', { x: 0, y: 1, w: 8, h: 3 }))
    await panel.pad('micall').click()
    await expect(panel.inspector().getByRole('button', { name: '複製按鈕' })).toBeDisabled()
    await expect(panel.inspector()).toContainText('沒有放得下的空位')
  })

  test('收合按鈕區_側欄跟著關閉', async ({ panel, page }) => {
    await panel.pad('outall').click()
    await page.getByRole('button', { name: '按鈕', exact: true }).click()
    await expect(panel.inspector()).toHaveCount(0)
  })
})

for (const [width, height] of [
  [400, 428],
  [620, 428],
  [900, 480],
] as const) {
  for (const view of ['single', 'overview'] as const) {
    test(`${width} × ${height} ${view} 第一列已經排滿_仍有空格可以新增，也能把按鈕移到下一列`, async ({ panel, page }) => {
      await page.setViewportSize({ width, height })
      await page.evaluate((to) => window.useView(to), view)
      await panel.startEditing()
      await expect(page.locator('[data-cell]')).toHaveCount(8)
      await panel.pad('micall').press('ArrowDown')
      await expect.poll(() => place(panel, 'micall')).toEqual([0, 1, 2, 1])
      await page.locator(cell(4, 1)).click()
      await panel.inspector().getByRole('button', { name: /^靜音/ }).click()
      await expect(panel.inspector().getByRole('heading', { name: '按鈕設定' })).toBeVisible()
      expect(Object.values((await panel.core()).pads).some(({ x, y }) => x === 4 && y === 1)).toBe(true)
    })
  }
}

/** 在空格新增一顆按鈕，開好側欄。 */
async function newPad(panel: PanelPage, use: string): Promise<string> {
  const before = Object.keys((await panel.core()).pads)
  await panel.page.locator(cell(0, 1)).click()
  await useIn(panel, use).click()
  await expect(panel.inspector().getByRole('heading', { name: '按鈕設定' })).toBeVisible()
  return Object.keys((await panel.core()).pads).find((id) => !before.includes(id))!
}

const useIn = (panel: PanelPage, use: string) => panel.inspector().locator('[data-use]').filter({ hasText: new RegExp(`^${use}`) })
/** 目前編輯的功能。 */
const now = (panel: PanelPage) => panel.inspector().locator('[data-now]')
/** 依序執行的步驟，或從幾個裡選一個的選項。 */
const rows = (panel: PanelPage) => panel.inspector().locator('[data-open]')
/** 「調整」的內容。 */
const items = (panel: PanelPage) => panel.inspector().locator('[data-item-row]')
const button = (panel: PanelPage, name: string) => panel.inspector().getByRole('button', { name, exact: true })
const choose = (panel: PanelPage, name: string, value: string) =>
  panel.inspector().getByRole('group', { name, exact: true }).getByRole('button', { name: value, exact: true }).click()
const target = (panel: PanelPage) => panel.inspector().getByRole('combobox', { name: '對象' })
const back = (panel: PanelPage) => panel.inspector().locator('[data-back]')
const functionOf = async (panel: PanelPage, id: string) => (await panel.core()).pads[id].function
const finish = (panel: PanelPage) => panel.page.getByRole('button', { name: '完成' }).click()

async function volume(panel: PanelPage, db: string) {
  const input = panel.inspector().getByRole('spinbutton', { name: '音量' })
  await input.fill(db)
  await input.blur()
}

test.describe('功能', () => {
  test.beforeEach(({ panel }) => panel.startEditing())

  test('一次調整多項_靜音並改音量，再按一次恢復，中途自己調過的不還原', async ({ panel }) => {
    const id = await newPad(panel, '一次調整多項')
    await expect(now(panel)).toContainText('調整 2 項')
    await expect(now(panel)).toBeFocused()
    await items(panel).nth(0).click()
    await target(panel).selectOption({ label: 'Browser → Topping DAC' })
    await expect(items(panel).nth(0)).toContainText('Browser → Topping DAC')
    await button(panel, '外觀').click()
    await panel.inspector().getByRole('textbox', { name: '文字', exact: true }).fill('專心')
    await finish(panel)

    const pad = panel.pad(id)
    await expect(pad).toHaveText('專心')
    await pad.click()
    await expect(pad).toHaveAttribute('aria-pressed', 'true')
    await expect(panel.level('f2')).toHaveValue('-20.0')
    await panel.slider('f2').press('ArrowUp')
    await expect(pad).toHaveAttribute('aria-pressed', 'mixed')
    await pad.click()
    await expect(panel.channel('f4').getByRole('button', { name: '靜音' })).toHaveAttribute('aria-pressed', 'false')
    await expect(panel.level('f2')).toHaveValue('-19.0')
  })

  test('音量與靜音_設為、增減與不變，至少要改變一樣，超過上限時套用上限', async ({ panel }) => {
    const id = await newPad(panel, '設定音量')
    await items(panel).first().click()
    const keepVolume = panel.inspector().getByRole('group', { name: '音量', exact: true }).getByRole('button', { name: '不變' })
    await expect(keepVolume).toBeDisabled()
    await volume(panel, '99')
    await expect.poll(() => functionOf(panel, id)).toMatchObject({ items: [{ faders: ['dac'], db: 12 }] })
    await volume(panel, '-60')
    await expect.poll(() => functionOf(panel, id)).toMatchObject({ items: [{ faders: ['dac'], db: '-inf' }] })
    await expect(items(panel).first()).toContainText('−∞ dB')
    await choose(panel, '音量', '增減')
    await expect.poll(() => functionOf(panel, id)).toEqual({ type: 'set', until: 'stay', items: [{ faders: ['dac'], by: -6 }] })
    await choose(panel, '靜音', '靜音')
    await keepVolume.click()
    await expect.poll(() => functionOf(panel, id)).toEqual({ type: 'set', until: 'stay', items: [{ faders: ['dac'], mute: true }] })
    await button(panel, '再按一次恢復原狀').click()
    await expect.poll(() => functionOf(panel, id)).toMatchObject({ until: 'press' })
    await expect(now(panel)).toContainText('總輸出 → Topping DAC，再按一次恢復原狀')
  })

  test('對象_依輸出分組並標示隱藏的；同一來源的所有推桿也包含之後新增的', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.request('fader.update', { id: 'f3', hidden: true }))
    const id = await newPad(panel, '靜音')
    await items(panel).first().click()
    await expect(target(panel).locator('optgroup')).toHaveCount(5)
    await expect(target(panel).locator('option', { hasText: '已隱藏' })).toHaveText(['Chat → Topping DAC (已隱藏)'])
    await target(panel).selectOption({ label: 'Chat (所有輸出)' })
    await page.evaluate(() => window.fakeCore.request('fader.add', { group: 'vmic', source: 'chat', name: '新的' }))
    await finish(panel)
    await panel.pad(id).click()
    const chats = Object.values((await panel.core()).faders).filter(({ source }) => source === 'chat')
    expect(chats).toHaveLength(4)
    expect(chats.every(({ mute }) => mute)).toBe(true)
  })

  test('依序執行_往裡面走再返回，加一步、換順序與刪除，復原後退回還在的那一層', async ({ panel, page }) => {
    const id = await newPad(panel, '依序執行')
    await expect(rows(panel)).toHaveCount(3)
    await rows(panel).nth(1).click()
    await expect(back(panel)).toHaveText(/睡前/)
    await expect(back(panel)).toBeFocused()
    await expect(panel.inspector().getByRole('heading', { name: '第 2 步要做什麼？' })).toBeVisible()
    await panel.inspector().getByRole('spinbutton', { name: '等多久' }).fill('2')
    await page.keyboard.press('Tab')
    await panel.inspector().getByRole('combobox', { name: '單位' }).selectOption({ label: '小時' })
    await expect.poll(() => functionOf(panel, id)).toMatchObject({ steps: [{}, { type: 'wait', seconds: 7200 }, {}] })
    await back(panel).click()
    await expect(rows(panel).nth(1)).toBeFocused()
    await expect(rows(panel).nth(1)).toContainText('2 小時')

    // 加的一步裡面還有自己的選項
    await button(panel, '＋ 加一步').click()
    await useIn(panel, '從幾個裡選一個').click()
    await expect(panel.inspector().getByRole('heading', { name: '第 4 步要做什麼？' })).toBeVisible()
    await rows(panel).nth(1).click()
    await expect(back(panel)).toHaveText(/從幾個裡選一個/)
    await panel.inspector().getByRole('textbox', { name: '名稱' }).fill('安靜')
    await expect.poll(async () => JSON.stringify(await functionOf(panel, id))).toContain('安靜')
    await page.keyboard.press('Tab')
    // 復原改名，再復原新增的那一步
    await page.getByRole('button', { name: '復原上一步 (Ctrl+Z)' }).click()
    await page.getByRole('button', { name: '復原上一步 (Ctrl+Z)' }).click()
    await expect(panel.inspector().getByRole('heading', { name: '按下時要做什麼？' })).toBeVisible()
    await expect(rows(panel)).toHaveCount(3)

    await button(panel, '等一段時間：往上').click()
    await expect(rows(panel).nth(0)).toContainText('等一段時間')
    await expect(rows(panel).nth(0)).toBeFocused()
    await button(panel, '刪除 靜音').click()
    await expect.poll(async () => (await functionOf(panel, id)) as object).toMatchObject({ steps: [{ type: 'wait' }, { type: 'set' }] })
  })

  test('等待之後放要按住的_在那一步說明原因，移到等待之前就能按', async ({ panel }) => {
    const id = await newPad(panel, '等一段時間')
    await now(panel).click()
    await useIn(panel, '依序執行').click()
    await expect(rows(panel)).toHaveText([/等一段時間/])
    await button(panel, '＋ 加一步').click()
    await useIn(panel, '按住說話').click()
    await expect(panel.inspector()).toContainText('這一步要一直按住才有作用')
    await back(panel).click()
    await expect(panel.inspector().getByRole('listitem').nth(1)).toContainText('這一步要一直按住才有作用')
    await expect(panel.pad(id)).toHaveCSS('border-style', 'dashed')
    expect((await panel.core()).pads[id].enabled).toBe(false)
    await button(panel, '解除靜音：往上').click()
    await expect(panel.inspector()).not.toContainText('這一步要一直按住才有作用')
    expect((await panel.core()).pads[id].enabled).toBe(true)
  })

  test('從幾個裡選一個_不限制幾個但至少留一個，按下後換到下一個', async ({ panel, page }) => {
    const id = await newPad(panel, '從幾個裡選一個')
    for (let count = 0; count < 7; count++) {
      await button(panel, '＋ 加一個').click()
      await expect(panel.inspector().getByRole('textbox', { name: '名稱' })).toHaveValue(`選項 ${count + 4}`)
      await back(panel).click()
    }
    await expect(rows(panel)).toHaveCount(10)
    for (let count = 0; count < 9; count++) await panel.inspector().getByRole('button', { name: /^刪除 (選項|會議|日常)/ }).last().click()
    await expect(rows(panel)).toHaveText([/夜間/])
    await expect(button(panel, '刪除 夜間')).toBeDisabled()
    await button(panel, '換到下一個').click()
    await finish(panel)
    await expect(panel.pad(id)).toContainText('自訂')
    await panel.pad(id).click()
    await expect(panel.pad(id)).toContainText('夜間')
    await expect(panel.level('dac')).toHaveValue('-20.0')
    await expect(page.getByRole('menu')).toHaveCount(0)
  })

  test('更換功能_原本的內容放進新的功能，不必重做；取消時不改變', async ({ panel }) => {
    const id = await newPad(panel, '設定音量')
    const before = await functionOf(panel, id)
    await now(panel).click()
    await expect(panel.inspector().locator('[data-use]').first()).toBeFocused()
    await button(panel, '取消').click()
    await expect(now(panel)).toBeFocused()
    expect(await functionOf(panel, id)).toEqual(before)
    await now(panel).click()
    await useIn(panel, '從幾個裡選一個').click()
    await expect.poll(() => functionOf(panel, id)).toEqual({
      type: 'choose',
      choices: [
        { name: '選項 1', function: before },
        { name: '選項 2', function: { type: 'set', until: 'stay', items: [] } },
      ],
    })
  })

  test('插件的指令有風險_一定要確認，不能取消；放進依序執行時外層也一樣', async ({ panel, page }) => {
    const id = await newPad(panel, '重啟 Matrix 音訊')
    const confirm = panel.inspector().getByRole('checkbox', { name: '要再按一次確認' })
    await expect(confirm).toBeChecked()
    await expect(confirm).toBeDisabled()
    await expect(panel.inspector()).toContainText('內容有風險')
    await now(panel).click()
    await useIn(panel, '依序執行').click()
    await expect(rows(panel)).toHaveText([/重啟 Matrix 音訊/])
    await expect(confirm).toBeDisabled()
    await finish(panel)
    await panel.pad(id).click()
    await expect(panel.pad(id)).toHaveText('再按一次確認')
    await panel.pad(id).click()
    await expect(page.getByRole('img', { name: 'Matrix 重新連線中…' })).toBeVisible()
  })

  test('任何功能都可以要求確認_勾選後第一次只提示', async ({ panel }) => {
    const id = await newPad(panel, '設定音量')
    await panel.inspector().getByRole('checkbox', { name: '要再按一次確認' }).check()
    await expect.poll(() => functionOf(panel, id)).toMatchObject({ confirm: true })
    await finish(panel)
    await panel.pad(id).click()
    await expect(panel.pad(id)).toHaveText('再按一次確認')
    await expect(panel.level('dac')).toHaveValue('0.0')
    await panel.pad(id).click()
    await expect(panel.level('dac')).toHaveValue('-20.0')
  })

  test('用插件的選項新增_帶入全部項目，選了就切換；調整裡也能選其他輸出的選項', async ({ panel, page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.panel.selectGroup('ws')
    })
    const id = await newPad(panel, '虛擬音效')
    await expect(rows(panel)).toHaveText([/關閉/, /Windows Sonic/, /Dolby Atmos/])
    await rows(panel).nth(2).click()
    await items(panel).first().click()
    await target(panel).selectOption({ label: '虛擬音效 · 耳機' })
    await panel.inspector().getByRole('combobox', { name: '要換成' }).selectOption({ label: 'Dolby Atmos for Headphones' })
    await expect.poll(() => functionOf(panel, id)).toHaveProperty('choices.2.function.items', [{ option: 'windows/spatial-ws2', item: 'dolby' }])
    await finish(panel)
    await expect(panel.pad(id)).toContainText('關閉')
    await panel.pad(id).click()
    await page.getByRole('menuitemradio', { name: 'Windows Sonic' }).click()
    await expect(page.getByRole('button', { name: '虛擬音效：Windows Sonic' })).toBeVisible()
    await expect(panel.pad(id)).toContainText('Windows Sonic')
  })

  test('用到的推桿被刪除_標示找不到目標，可以改選別的', async ({ panel, page }) => {
    const id = await newPad(panel, '設定音量')
    await items(panel).first().click()
    await target(panel).selectOption({ label: 'System → Topping DAC' })
    await page.evaluate(() => window.fakeCore.unlink('f2'))
    await panel.editChannel('f2')
    await panel.inspector().getByRole('button', { name: '刪除' }).click()
    await expect(panel.pad(id)).toHaveCSS('border-style', 'dashed')
    await panel.pad(id).click()
    await items(panel).first().click()
    await expect(target(panel).locator('option:checked')).toHaveText('找不到目標')
    await target(panel).selectOption({ label: 'Chat → Topping DAC' })
    await expect(panel.pad(id)).toHaveCSS('border-style', 'solid')
  })
})

test.describe('記下目前的狀態', () => {
  test('新增後先只列出前幾項；按下後音量、靜音與選項都恢復', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await panel.startEditing()
    const sent = await recordRequests(page)
    const id = await newPad(panel, '記下目前的狀態')
    expect((await sent.jsonValue()).find(({ method }) => method === 'pad.add')?.params).toMatchObject({
      function: { type: 'set', until: 'stay', items: [], capture: true },
    })
    await expect(items(panel)).toHaveCount(4)
    await panel.inspector().getByRole('button', { name: /^顯示全部 \d+ 項$/ }).click()
    await expect(items(panel).nth(4)).toBeFocused()
    expect(await items(panel).count()).toBeGreaterThan(20)
    await finish(panel)

    const values = async () => {
      const { faders, options } = await panel.core()
      return [
        Object.values(faders).filter(({ listed }) => listed).map(({ id: fader, db, mute, group }) => [fader, db, mute, group]),
        Object.values(options).map(({ id: option, value }) => [option, value]),
      ]
    }
    const saved = await values()
    await panel.slider('f1').press('End')
    await panel.slider('dac').press('ArrowDown')
    await panel.channel('f2').getByRole('button', { name: '靜音' }).click()
    await outputButton(page, '喇叭').click()
    await page.getByRole('button', { name: /虛擬音效/ }).click()
    await page.getByRole('menuitemradio', { name: 'Dolby Atmos' }).click()
    await panel.channel('w1').locator('.title').click()
    await page.getByRole('menuitem', { name: '輸出到' }).click()
    await page.getByRole('menuitemradio', { name: '耳機' }).click()
    await expect(panel.channel('w1')).toHaveCount(0)
    expect(await values()).not.toEqual(saved)

    await panel.pad(id).click()
    await expect.poll(values).toEqual(saved)
  })

  test('重新記下_換成目前的音量，讀不到的推桿保留原本的，可以復原', async ({ panel, page }) => {
    await panel.startEditing()
    const id = await newPad(panel, '記下目前的狀態')
    const level = async (fader: string) => {
      const fn = await functionOf(panel, id)
      return fn.type === 'set' ? fn.items.find((item) => 'faders' in item && item.faders[0] === fader) : undefined
    }
    await finish(panel)
    await panel.slider('f2').press('0')
    await panel.slider('f1').press('0')
    await page.evaluate(() => window.fakeCore.change('faders', 'f1', { availability: 'absent' }))
    await panel.startEditing()
    await panel.pad(id).click()
    await button(panel, '全部換成目前的狀態').click()
    await expect.poll(() => level('f2')).toMatchObject({ db: 0 })
    expect(await level('f1')).toMatchObject({ db: -12 })
    await page.getByRole('button', { name: '復原上一步 (Ctrl+Z)' }).click()
    await expect.poll(() => level('f2')).toMatchObject({ db: -6 })
  })
})
