import type { Page } from '@playwright/test'
import { expect, outputButton, test, type PanelPage } from './fixtures.ts'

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
    await inspector.getByRole('textbox', { name: '文字' }).fill('會議開始前先把麥克風全部靜音')
    await inspector.getByRole('button', { name: '外觀' }).click()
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
    await panel.inspector().getByRole('button', { name: '刪除', exact: true }).click()
    await expect(panel.pad('outall')).toHaveCount(0)
    await panel.inspector().getByRole('button', { name: '復原' }).click()
    await expect(panel.pad('outall')).toHaveAttribute('aria-pressed', 'true')
    expect(await place(panel, 'outall')).toEqual([2, 0, 2, 1])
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
      await panel.inspector().getByRole('button', { name: /^空白按鈕/ }).click()
      await expect(panel.inspector().getByRole('heading', { name: '按鈕設定' })).toBeVisible()
      expect(Object.values((await panel.core()).pads).some(({ x, y }) => x === 4 && y === 1)).toBe(true)
    })
  }
}

/** 在空格新增一顆按鈕，開好側欄。`targets` 是範本留給使用者選的對象。 */
async function newPad(panel: PanelPage, template: string, targets: Record<string, string> = {}): Promise<string> {
  const before = Object.keys((await panel.core()).pads)
  await panel.page.locator(cell(0, 1)).click()
  await panel.inspector().getByRole('button', { name: template }).click()
  for (const [purpose, label] of Object.entries(targets)) {
    await expect(panel.inspector().getByRole('button', { name: '新增按鈕' })).toBeDisabled()
    await panel.inspector().getByRole('combobox', { name: purpose }).selectOption({ label })
  }
  if (Object.keys(targets).length > 0) await panel.inspector().getByRole('button', { name: '新增按鈕' }).click()
  await expect(panel.inspector().getByRole('heading', { name: '按鈕設定' })).toBeVisible()
  return Object.keys((await panel.core()).pads).find((id) => !before.includes(id))!
}

const add = (panel: PanelPage, action: string) =>
  panel.inspector().getByRole('combobox', { name: '加入動作…' }).selectOption({ label: action })

const card = (panel: PanelPage, name: string) => panel.inspector().getByRole('region', { name, exact: true })

const finish = (panel: PanelPage) => panel.page.getByRole('button', { name: '完成' }).click()

test.describe('動作', () => {
  test.beforeEach(({ panel }) => panel.startEditing())

  test('切換_開啟後靜音並改音量，中途自己調過的不還原', async ({ panel }) => {
    const id = await newPad(panel, '空白按鈕')
    await panel.inspector().getByRole('textbox', { name: '文字' }).fill('專心')
    await add(panel, '靜音')
    await card(panel, '靜音').getByRole('combobox').selectOption({ label: 'Browser → Topping DAC' })
    await add(panel, '設定音量')
    await card(panel, '設定音量').getByRole('combobox').selectOption({ label: 'System → Topping DAC' })
    await card(panel, '設定音量').getByRole('spinbutton').fill('-20')
    await card(panel, '設定音量').getByRole('spinbutton').blur()
    await panel.inspector().getByRole('group', { name: '按法' }).getByRole('button', { name: '切換' }).click()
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

  test('按住_按著時降低音量，放開後恢復', async ({ panel, page }) => {
    const id = await newPad(panel, '壓低音樂', { '增減音量 -12 dB': 'Browser → Topping DAC' })
    await expect(card(panel, '增減音量').getByRole('spinbutton')).toHaveValue('-12')
    await finish(panel)
    await panel.pad(id).hover()
    await page.mouse.down()
    await expect(panel.level('f4')).toHaveValue('-21.0')
    await page.mouse.up()
    await expect(panel.level('f4')).toHaveValue('-9.0')
  })

  test('範本不猜對象_全部選好才能新增，取消後不留下按鈕', async ({ panel }) => {
    const count = async () => Object.keys((await panel.core()).pads).length
    const before = await count()
    const inspector = panel.inspector()
    await panel.page.locator(cell(0, 1)).click()
    await inspector.getByRole('button', { name: '開會模式' }).click()
    const target = inspector.getByRole('combobox', { name: '靜音', exact: true })
    await expect(target.locator('option:checked')).toHaveText('請選擇推桿')
    await target.selectOption({ label: '多支推桿…' })
    await expect(inspector.getByRole('checkbox', { checked: true })).toHaveCount(0)
    await inspector.getByRole('button', { name: '取消' }).click()
    expect(await count()).toBe(before)
    await panel.page.locator(cell(0, 1)).click()

    const id = await newPad(panel, '開會模式', { 靜音: 'Chat → Topping DAC', '設定音量 -20 dB': 'System → Topping DAC' })
    expect((await panel.core()).pads[id].actions).toEqual([
      { type: 'mute', target: { faders: ['f3'] }, value: 'on' },
      { type: 'volume', target: { faders: ['f2'] }, db: -20 },
    ])
  })

  test('按一下_依序執行，並可調整順序', async ({ panel }) => {
    const id = await newPad(panel, '夜間音量')
    await add(panel, '增減音量')
    await card(panel, '增減音量').getByRole('combobox').selectOption({ label: '總輸出 → Topping DAC' })
    const actions = async () => (await panel.core()).pads[id].actions.map(({ type }) => type)
    expect(await actions()).toEqual(['volume', 'adjust'])
    await card(panel, '增減音量').getByRole('button', { name: '增減音量 ↑' }).click()
    await expect.poll(actions).toEqual(['adjust', 'volume'])
    await finish(panel)
    await panel.pad(id).click()
    await expect(panel.level('dac')).toHaveValue('-20.0')
  })

  test('多選項_各有自己的動作，按鈕顯示目前符合的選項', async ({ panel, page }) => {
    const id = await newPad(panel, '空白按鈕')
    const inspector = panel.inspector()
    await inspector.getByRole('button', { name: '多選項' }).click()
    await inspector.getByRole('textbox', { name: '選項名稱' }).fill('小聲')
    await add(panel, '設定音量')
    await card(panel, '設定音量').getByRole('spinbutton').fill('-30')
    await card(panel, '設定音量').getByRole('spinbutton').blur()
    await inspector.getByRole('button', { name: '選項 2', exact: true }).click()
    await inspector.getByRole('textbox', { name: '選項名稱' }).fill('大聲')
    await expect(inspector.getByRole('combobox', { name: '加入動作…' }).getByRole('option', { name: '增減音量' })).toHaveCount(0)
    await add(panel, '設定音量')
    await card(panel, '設定音量').getByRole('spinbutton').fill('99')
    await card(panel, '設定音量').getByRole('spinbutton').blur()
    // 超過上限時套用上限
    await expect(card(panel, '設定音量').getByRole('spinbutton')).toHaveValue('12')
    await inspector.getByRole('button', { name: '換下一個' }).click()
    await finish(panel)
    await expect(panel.pad(id)).toContainText('自訂')
    await panel.pad(id).click()
    await expect(panel.pad(id)).toContainText('小聲')
    await panel.pad(id).click()
    await expect(panel.pad(id)).toContainText('大聲')
    await expect(panel.level('dac')).toHaveValue('+12.0')
    await expect(page.getByRole('menu')).toHaveCount(0)
  })

  test('多支推桿_勾選的一起靜音', async ({ panel }) => {
    const id = await newPad(panel, '空白按鈕')
    await add(panel, '靜音')
    await card(panel, '靜音').getByRole('combobox').selectOption({ label: '多支推桿…' })
    const list = card(panel, '靜音').getByRole('group', { name: '多支推桿…' })
    await list.getByRole('checkbox', { name: 'Chat' }).first().check()
    await finish(panel)
    await panel.pad(id).click()
    const { f1, f2, f3 } = (await panel.core()).faders
    expect([f1.mute, f2.mute, f3.mute]).toEqual([true, false, true])
  })

  test('同一來源的所有推桿_新增的推桿也算在內', async ({ panel }) => {
    const id = await newPad(panel, '空白按鈕')
    await add(panel, '靜音')
    await card(panel, '靜音').getByRole('combobox').selectOption({ label: 'Chat：所有輸出' })
    await panel.page.evaluate(() =>
      window.fakeCore.request('fader.add', { group: 'vmic', source: 'chat', name: '新的' }),
    )
    await finish(panel)
    await panel.pad(id).click()
    const chats = Object.values((await panel.core()).faders).filter(({ source }) => source === 'chat')
    expect(chats).toHaveLength(4)
    expect(chats.every(({ mute }) => mute)).toBe(true)
  })

  test('插件的指令有風險_只能按一下，按下後要再確認', async ({ panel, page }) => {
    const id = await newPad(panel, '空白按鈕')
    await add(panel, '重啟 Matrix 音訊')
    const inspector = panel.inspector()
    for (const name of ['切換', '按住', '多選項'])
      await expect(inspector.getByRole('button', { name, exact: true })).toBeDisabled()
    await expect(inspector).toContainText('指令沒有原狀可以恢復')
    await expect(inspector).toContainText('按下後一定要再確認一次')
    await finish(panel)
    await panel.pad(id).click()
    await expect(panel.pad(id)).toHaveText('再按一次確認')
    await panel.pad(id).click()
    await expect(page.getByRole('img', { name: 'Matrix 重新連線中…' })).toBeVisible()
  })

  test('用插件的選項新增_帶入全部項目，按下後切換', async ({ panel, page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.panel.selectGroup('ws')
    })
    const id = await newPad(panel, '虛擬音效')
    const inspector = panel.inspector()
    await expect(inspector.getByRole('button', { name: 'Dolby Atmos', exact: true })).toBeVisible()
    await expect(card(panel, '切換選項').getByRole('combobox', { name: '切換選項', exact: true })).toHaveValue(
      'windows/spatial-ws',
    )
    await finish(panel)
    await expect(panel.pad(id)).toContainText('關閉')
    await panel.pad(id).click()
    await page.getByRole('menuitemradio', { name: 'Windows Sonic', exact: false }).click()
    await expect(page.getByRole('button', { name: '虛擬音效：Windows Sonic' })).toBeVisible()
    await expect(panel.pad(id)).toContainText('Windows Sonic')
  })

  test('用到的推桿被刪除_標示找不到目標，可以改選別的', async ({ panel, page }) => {
    const id = await newPad(panel, '夜間音量')
    await card(panel, '設定音量').getByRole('combobox').selectOption({ label: 'System → Topping DAC' })
    await page.evaluate(() => window.fakeCore.unlink('f2'))
    await panel.editChannel('f2')
    await panel.inspector().getByRole('button', { name: '刪除' }).click()
    await expect(panel.pad(id)).toHaveCSS('border-style', 'dashed')
    await panel.pad(id).click()
    const target = card(panel, '設定音量').getByRole('combobox')
    await expect(target.locator('option:checked')).toHaveText('找不到目標')
    await target.selectOption({ label: 'Chat → Topping DAC' })
    await expect(panel.pad(id)).toHaveCSS('border-style', 'solid')
  })
})

test.describe('場景', () => {
  test('從目前狀態建立場景_套用後音量、靜音與選項都恢復', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await panel.startEditing()
    const id = await newPad(panel, '套用場景')
    await expect(card(panel, '套用場景').getByRole('combobox')).toHaveText(/場景 1/)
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

  test('刪除場景_按鈕標示找不到目標，可以復原上一步；沒有按鈕使用的場景仍可選', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.request('scene.add', { name: '以前存的' }))
    await panel.startEditing()
    const id = await newPad(panel, '空白按鈕')
    await add(panel, '套用場景')
    const scene = card(panel, '套用場景')
    const chosen = scene.getByRole('combobox').locator('option:checked')
    await expect(chosen).toHaveText('以前存的')
    await scene.getByRole('button', { name: '把目前狀態存成場景' }).click()
    await expect(chosen).toHaveText('場景 2')
    await scene.getByRole('button', { name: '刪除場景' }).click()
    await expect(chosen).toHaveText('找不到目標')
    await expect(scene.getByRole('combobox').locator('option')).toHaveText(['找不到目標', '以前存的'])
    await expect(panel.pad(id)).toHaveCSS('border-style', 'dashed')
    await page.getByRole('button', { name: '復原上一步 (Ctrl+Z)' }).click()
    await expect(chosen).toHaveText('場景 2')
    await expect(panel.pad(id)).toHaveCSS('border-style', 'solid')
  })

  test('更新場景_改存目前的狀態；另存與改名', async ({ panel }) => {
    await panel.startEditing()
    const id = await newPad(panel, '套用場景')
    const scene = card(panel, '套用場景')
    await scene.getByRole('textbox', { name: '場景名稱' }).fill('錄音')
    await expect(scene.getByRole('combobox')).toHaveText(/錄音/)
    /** 編輯版面時不能調整音量，所以先離開。 */
    const adjust = async (key: string) => {
      await finish(panel)
      await panel.slider('f1').press(key)
      await panel.startEditing()
      await panel.pad(id).click()
    }
    await adjust('0')
    await scene.getByRole('button', { name: '更新成目前狀態' }).click()
    await expect(scene.getByRole('button', { name: '已更新' })).toBeVisible()
    await adjust('End')
    await scene.getByRole('button', { name: '把目前狀態存成場景' }).click()
    await expect(scene.getByRole('combobox').locator('option:checked')).toHaveText('場景 2')
    await scene.getByRole('combobox').selectOption({ label: '錄音' })
    await finish(panel)
    await panel.pad(id).click()
    await expect(panel.level('f1')).toHaveValue('0.0')
  })
})
