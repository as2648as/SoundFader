/** 把推桿拖到別的輸出。能不能拖、能放在哪裡只看插件的宣告，所以用自己取名的選項測，不用真的插件的名稱與代號。 */
import type { Locator, Page } from '@playwright/test'
import { plainView } from '../fixtures/plain-view.ts'
import { openWithViews } from './fake-views.ts'
import { arranged, card, chooseLayout, expect, painted, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const SIZES = [[620, 428], [400, 428]] as const
const LANGUAGES = ['zh-TW', 'zh-CN', 'ja', 'en'] as const

/** f1 在 dac，可以換到 win 與 vmic；`auto` 不代表特定的輸出，phone 沒有宣告。 */
const declare = (page: Page, change: object = {}) =>
  page.evaluate((more) => {
    window.fakeCore.addOption({
      id: 'matrix/through',
      plugin: 'matrix',
      name: 'Goes through',
      value: 'one',
      targets: ['f1'],
      moves: true,
      items: [
        { id: 'auto', name: 'Automatic' },
        { id: 'one', name: 'One', group: 'dac' },
        { id: 'two', name: 'Two', group: 'win' },
        { id: 'three', name: 'Three', group: 'vmic' },
      ],
      ...more,
    })
  }, change)

const title = (page: Page, id = 'f1') => page.locator(`[data-channel="${id}"] [data-title]`)
const output = (page: Page, id: string) => page.locator(`[role=tab][data-output=${id}]`)
const ghost = (page: Page) => page.locator('[data-moved]')
/** 每個輸出是不同的推桿，換過去後代號是 `<原本的>@<輸出>`。 */
const groupOf = (page: Page, id = 'f1') =>
  page.evaluate((fader) => {
    const all = Object.values(window.panel.snapshot.faders)
    return all.find((one) => one.listed && one.id.split('@')[0] === fader)?.group
  }, id)

const middle = async (target: Locator) => {
  const { x, y, width, height } = (await target.boundingBox())!
  return [x + width / 2, y + height / 2] as const
}
const moveOver = async (page: Page, target: Locator) => page.mouse.move(...(await middle(target)), { steps: 6 })

/** 按住名稱並開始拖曳。 */
async function pick(page: Page, source = title(page)) {
  await source.scrollIntoViewIfNeeded()
  const [x, y] = await middle(source)
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + 8, y + 4, { steps: 3 })
  await expect(ghost(page)).toBeVisible()
}

/** 每個輸出能不能放下。 */
const marks = (page: Page, where = '[role=tab]') =>
  page.locator(`${where}[data-accepts]`).evaluateAll((all) =>
    Object.fromEntries(all.map((one) => {
      const { output, group, copy, accepts } = (one as HTMLElement).dataset
      return [output ?? group ?? copy, accepts]
    })),
  )
const MARKS = { dac: 'here', win: 'yes', vmic: 'yes', phone: 'no' }

/** 換輸出與調整音量的要求。 */
const changes = async (sent: Awaited<ReturnType<typeof recordRequests>>) =>
  (await sent.jsonValue()).filter(({ method }) => ['function.run', 'fader.set', 'fader.hold', 'fader.mute', 'fader.solo', 'fader.order'].includes(method))
const SET = (item: string) => ({
  method: 'function.run',
  params: { function: { type: 'set', until: 'stay', items: [{ option: 'matrix/through', item }] } },
})

/** 放下或取消後，畫面上不留下任何東西。 */
async function expectClean(page: Page) {
  await expect(ghost(page)).toHaveCount(0)
  await expect(page.locator('[data-accepts], [data-over], .moving, .moved')).toHaveCount(0)
}

test('拖到別的輸出放下_和從選單選擇送出相同的要求，等待時看得出來，確認後換過去', async ({ panel, page }) => {
  await declare(page)
  const sent = await recordRequests(page)
  await pick(page)
  await expect(ghost(page)).toHaveText('麥克風')
  expect(await marks(page)).toEqual(MARKS)
  await moveOver(page, output(page, 'win'))
  await expect(output(page, 'win')).toHaveAttribute('data-over', '')
  await page.mouse.up()
  await expectClean(page)
  expect(await changes(sent)).toEqual([SET('two')])
  await expect(panel.channel('f1')).toHaveClass(/pending/)
  expect(await groupOf(page)).toBe('dac')
  await expect.poll(() => groupOf(page)).toBe('win')
  await output(page, 'win').click()
  await expect(panel.channel('f1@win')).toBeVisible()

  // 從選單換回去
  await title(page, 'f1@win').click()
  await page.getByRole('menuitem', { name: 'Goes through' }).click()
  await page.getByRole('menuitemradio', { name: 'One' }).click()
  expect(await changes(sent)).toEqual([SET('two'), SET('one')])
})

for (const [name, change] of [
  ['沒有宣告選項', null],
  ['選項不會移動推桿', { moves: false }],
  ['選項屬於別的推桿', { targets: ['f2'] }],
  ['沒有項目代表別的輸出', { items: [{ id: 'one', name: 'One', group: 'dac' }, { id: 'auto', name: 'Automatic' }] }],
] as const) {
  test(`${name}_不能拖曳，點一下照常開啟選單`, async ({ page }) => {
    if (change) await declare(page, change)
    const sent = await recordRequests(page)
    const [x, y] = await middle(title(page))
    await page.mouse.move(x, y)
    await page.mouse.down()
    await moveOver(page, output(page, 'win'))
    await expectClean(page)
    await page.mouse.up()
    expect(await changes(sent)).toEqual([])
    await page.mouse.click(x, y)
    await expect(page.getByRole('menu', { name: '麥克風' })).toBeVisible()
  })
}

test('選項目前不能用_不能拖曳', async ({ page }) => {
  await page.evaluate(() => window.fakeCore.unready.add('matrix/through'))
  await declare(page)
  await moveOver(page, title(page))
  await page.mouse.down()
  await moveOver(page, output(page, 'win'))
  await expectClean(page)
  await page.mouse.up()
})

test('別的插件有同名的輸出_不能放下', async ({ page }) => {
  await page.evaluate(() => {
    window.fakeCore.addManyOutputs()
    window.panel.selectGroup('ws')
  })
  const names = await page.evaluate(() => ['win', 'ws'].map((id) => window.panel.groups.find((group) => group.id === id)!.name))
  expect(names[0]).toBe(names[1])
  const sent = await recordRequests(page)
  await pick(page, title(page, 'w1'))
  expect(await marks(page)).toMatchObject({ win: 'no', ws: 'here', ws2: 'yes' })
  await moveOver(page, output(page, 'win'))
  await page.mouse.up()
  await expectClean(page)
  expect(await changes(sent)).toEqual([])
  expect(await groupOf(page, 'w1')).toBe('ws')
})

test('屬於整個插件的選項也會移動推桿_照樣標示在輸出並從選單改選，不影響拖曳；推桿自己的選項不出現在輸出', async ({ page }) => {
  await declare(page)
  await declare(page, {
    id: 'matrix/main',
    name: 'Main',
    value: 'two',
    targets: [],
    items: [{ id: 'one', name: 'One', group: 'dac' }, { id: 'two', name: 'Two', group: 'win' }],
  })
  await page.evaluate(() => window.useView('overview'))
  await arranged(page)
  const badge = (id: string) => card(page, id).getByRole('img', { name: '目前是Main', includeHidden: true })
  await expect(badge('win')).toHaveCount(1)
  await expect(badge('dac')).toHaveCount(0)
  // f1 目前的項目代表 dac，但那是推桿自己的選項
  await expect(card(page, 'dac').locator('.badge')).toHaveCount(0)
  await card(page, 'dac').getByRole('heading').click({ button: 'right' })
  await expect(page.getByRole('menuitemcheckbox', { name: '設為Main' })).toBeVisible()
  await expect(page.getByRole('menu')).not.toContainText('Goes through')
  await page.getByRole('menuitemcheckbox', { name: '設為Main' }).click()
  await expect(badge('dac')).toHaveCount(1)

  // 只有自己宣告的推桿能拖，而且送出的是推桿自己的選項
  const sent = await recordRequests(page)
  await moveOver(page, title(page, 'f2'))
  await page.mouse.down()
  await moveOver(page, card(page, 'win'))
  await expectClean(page)
  await page.mouse.up()
  await pick(page)
  expect(await marks(page, '.card')).toEqual(MARKS)
  await moveOver(page, card(page, 'win'))
  await page.mouse.up()
  expect(await changes(sent)).toEqual([SET('two')])
})

for (const [name, target] of [
  ['目前所在的輸出', (page: Page) => output(page, 'dac')],
  ['不能放下的輸出', (page: Page) => output(page, 'phone')],
  ['不是輸出的地方', (page: Page) => page.locator('[data-pad=micall]')],
  ['原本的名稱', (page: Page) => title(page)],
] as const) {
  test(`放在${name}_不做任何事，也不算點擊`, async ({ page }) => {
    await declare(page)
    const sent = await recordRequests(page)
    await output(page, 'win').click()
    await output(page, 'dac').click()
    await pick(page)
    await moveOver(page, target(page))
    await page.mouse.up()
    await expectClean(page)
    await painted(page)
    expect(await changes(sent)).toEqual([])
    await expect(page.getByRole('menu')).toHaveCount(0)
    expect(await page.evaluate(() => window.panel.selectedGroup!.id)).toBe('dac')
  })
}

for (const [name, cancel] of [
  ['按 Esc', (page: Page) => page.keyboard.press('Escape')],
  ['視窗失去焦點', (page: Page) => page.evaluate(() => void window.dispatchEvent(new Event('blur')))],
  ['視窗隱藏', (page: Page) => page.evaluate(() => void document.dispatchEvent(new Event('visibilitychange')))],
  ['指標被系統中斷', (page: Page) => page.evaluate(() => void window.dispatchEvent(new PointerEvent('pointercancel')))],
  ['插件斷線', (page: Page) => page.evaluate(() => window.fakeCore.setPluginState('matrix', 'offline'))],
  ['插件不再宣告', (page: Page) => page.evaluate(() => window.fakeCore.change('options', 'matrix/through', { targets: [] }))],
  ['推桿消失', (page: Page) => page.evaluate(() => {
    window.fakeCore.unlink('f1')
    return window.fakeCore.request('fader.remove', { id: 'f1' })
  })],
  ['進入編輯版面', (page: Page) => page.evaluate(() => window.panel.editor.enter())],
  ['換成別的排法', (page: Page) => page.evaluate(() => window.useView('overview'))],
] as const) {
  test(`拖曳時${name}_取消，放開後不切換也不算點擊`, async ({ page }) => {
    await declare(page)
    const sent = await recordRequests(page)
    await pick(page)
    await moveOver(page, output(page, 'win'))
    await cancel(page)
    await expectClean(page)
    await page.mouse.up()
    await painted(page)
    await expectClean(page)
    expect(await changes(sent)).toEqual([])
    expect(await page.evaluate(() => window.panel.selectedGroup!.id)).toBe('dac')
  })
}

test('滑鼠還在名稱上就被取消_放開不算點擊，下一次點擊照常', async ({ page }) => {
  await declare(page)
  await pick(page)
  await page.evaluate(() => void window.dispatchEvent(new Event('blur')))
  await expectClean(page)
  await page.mouse.up()
  await painted(page)
  await expect(page.getByRole('menu')).toHaveCount(0)
  await title(page).click()
  await expect(page.getByRole('menu', { name: '麥克風' })).toBeVisible()
})

test('拖曳被取消後_可以再拖一次', async ({ page }) => {
  await declare(page)
  const sent = await recordRequests(page)
  await pick(page)
  await page.keyboard.press('Escape')
  await page.mouse.up()
  await pick(page)
  await moveOver(page, output(page, 'vmic'))
  await page.mouse.up()
  expect(await changes(sent)).toEqual([SET('three')])
})

test('按下後只移動一點就放開_是點擊，開啟選單', async ({ page }) => {
  await declare(page)
  const [x, y] = await middle(title(page))
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x + 3, y + 2, { steps: 3 })
  await expectClean(page)
  await page.mouse.up()
  await expect(page.getByRole('menu', { name: '麥克風' })).toBeVisible()
})

test('拖曳經過推桿並轉動滾輪_音量與選到的輸出都不變；推桿的音量改變時不中斷', async ({ panel, page }) => {
  await declare(page)
  const levels = () => page.evaluate(() => Object.values(window.panel.snapshot.faders).map(({ id, db }) => [id, db]))
  const sent = await recordRequests(page)
  const before = await levels()
  await pick(page)
  for (const id of ['f1', 'f2', 'dac']) {
    await moveOver(page, panel.slider(id))
    await page.mouse.wheel(0, 120)
    await page.mouse.wheel(0, -240)
  }
  await painted(page)
  expect(await levels()).toEqual(before)
  await page.evaluate(() => window.fakeCore.changeElsewhere('f1', -30))
  await expect(panel.level('f1')).toHaveValue('-30.0')
  await moveOver(page, output(page, 'win'))
  await page.mouse.up()
  expect(await changes(sent)).toEqual([SET('two')])
})

test('推桿、數值與按鈕_照常操作，不會開始拖曳', async ({ panel, page }) => {
  await declare(page)
  for (const part of [panel.slider('f1'), panel.level('f1'), panel.channel('f1').getByRole('button', { name: '靜音' })]) {
    await moveOver(page, part)
    await page.mouse.down()
    await moveOver(page, output(page, 'win'))
    await expectClean(page)
    await page.mouse.up()
  }
  expect(await groupOf(page)).toBe('dac')
})

test('插件沒有照著切換_推桿留在原位並用訊息說明', async ({ panel, page }) => {
  await declare(page)
  await page.evaluate(() => window.fakeCore.refusing.add('matrix/through'))
  await pick(page)
  await moveOver(page, output(page, 'win'))
  await page.mouse.up()
  await expect(page.getByText('無法變更「Goes through」')).toBeVisible()
  await expect(panel.channel('f1')).not.toHaveClass(/pending/)
  expect(await groupOf(page)).toBe('dac')
})

test('要再確認一次的選項_第一次放下只提示，再放一次才切換', async ({ page }) => {
  await declare(page, { risky: true })
  const drop = async () => {
    await pick(page)
    await moveOver(page, output(page, 'win'))
    await page.mouse.up()
  }
  await drop()
  await expect(page.getByText('再按一次確認「Goes through」')).toBeVisible()
  expect(await page.evaluate(() => window.panel.snapshot.options['matrix/through'].pending)).toBe(false)
  await drop()
  await expect.poll(() => groupOf(page)).toBe('win')
})

test('換到別的輸出後進入編輯版面_沒有可以復原的步驟', async ({ page }) => {
  await declare(page)
  await pick(page)
  await moveOver(page, output(page, 'win'))
  await page.mouse.up()
  await expect.poll(() => groupOf(page)).toBe('win')
  await page.getByRole('button', { name: '編輯版面', exact: true }).click()
  await expect(page.locator('[data-undo]')).toBeDisabled()
  await page.keyboard.press('Control+z')
  await painted(page)
  expect(await groupOf(page)).toBe('win')
})

test('編輯版面時_名稱不能拖曳，把手只換順序，不標示輸出', async ({ panel, page }) => {
  await declare(page)
  await panel.startEditing()
  const sent = await recordRequests(page)
  await moveOver(page, title(page))
  await page.mouse.down()
  await moveOver(page, output(page, 'win'))
  await expectClean(page)
  await page.mouse.up()
  const [x, y] = await middle(panel.channel('f1').locator('[data-grip]'))
  await page.mouse.move(x, y)
  await page.mouse.down()
  await moveOver(page, panel.channel('f3'))
  await expect(ghost(page)).toHaveCount(0)
  await expect(page.locator('[data-accepts]')).toHaveCount(0)
  await page.mouse.up()
  expect((await changes(sent)).map(({ method }) => method)).toEqual(['fader.order'])
  expect(await groupOf(page)).toBe('dac')
})

test.describe('各種畫面', () => {
  /** 拖到 win 放下，確認標示正確。 */
  async function moves(page: Page, target: Locator, where: string, expected: object = MARKS) {
    const sent = await recordRequests(page)
    await pick(page)
    expect(await marks(page, where)).toEqual(expected)
    await moveOver(page, target)
    await expect(target).toHaveAttribute('data-over', '')
    await page.mouse.up()
    await expectClean(page)
    expect(await changes(sent)).toEqual([SET('two')])
  }

  for (const [name, options] of [
    ['上方的分頁', { outputs: 'top' }],
    ['只留圖示的清單', { outputs: 'left', listWidth: 64 }],
    ['右側的清單與橫向推桿', { outputs: 'right', direction: 'horizontal' }],
  ] as [string, Record<string, string | number>][]) {
    test(`單一輸出：${name}_都可以放下`, async ({ page }) => {
      await declare(page)
      await page.evaluate((to) => window.useLayout('single', to), options)
      await painted(page)
      await moves(page, output(page, 'win'), '[role=tab]')
    })
  }

  for (const direction of ['vertical', 'horizontal'] as const) {
    test(`總覽 ${direction}_展開與收合的輸出都可以放下`, async ({ page }) => {
      await declare(page)
      await page.evaluate((to) => {
        window.useView('overview', to)
        window.panel.setFolded(['win'], true)
      }, direction)
      await arranged(page)
      await expect(card(page, 'win')).toHaveAttribute('data-folded', '')
      await moves(page, card(page, 'win'), '.card')
      await expect.poll(() => groupOf(page)).toBe('win')
    })
  }

  test('收合側欄_側欄與展開的都可以放下', async ({ page }) => {
    await declare(page)
    await chooseLayout(page, 'side')
    await page.evaluate(() => window.panel.setFolded(['win', 'vmic', 'phone'], true))
    await arranged(page)
    await moves(page, card(page, 'win'), '.card')
  })

  test('備用的排法與備用的推桿樣式_照樣能拖曳，音量改變時不中斷', async ({ page }) => {
    await declare(page)
    await page.evaluate(async () => {
      for (const id of ['soundfader.layouts', 'soundfader.styles']) await window.fakeCore.request('plugin.disable', { id })
    })
    await arranged(page)
    await pick(page)
    await page.evaluate(() => window.fakeCore.changeElsewhere('f1', -30))
    await painted(page)
    await moveOver(page, card(page, 'win'))
    await page.mouse.up()
    await expect.poll(() => groupOf(page)).toBe('win')
  })

  for (const [width, height] of SIZES) {
    for (const language of LANGUAGES) {
      test(`視窗 ${width}×${height} ${language}_指到選擇列才展開清單，放下後收回`, async ({ page }, info) => {
        await page.setViewportSize({ width, height })
        await page.evaluate((to) => window.panel.updateSettings({ language: to }), language)
        await declare(page)
        await painted(page)
        const bar = page.locator('[data-opens=outputs]')
        await pick(page)
        await expect(bar).toHaveAttribute('data-accepts', 'yes')
        await expect(page.locator('.picker [data-popup]')).toHaveCount(0)
        await moveOver(page, bar)
        await expect.poll(() => marks(page)).toEqual(MARKS)
        // 展開後不再標示，放在這裡沒有作用
        await expect(bar).toHaveAttribute('data-accepts', 'here')
        await moveOver(page, output(page, 'win'))
        await expect(ghost(page)).toBeInViewport({ ratio: 1 })
        await page.screenshot({ path: info.outputPath('picker.png') })
        await page.mouse.up()
        await expectClean(page)
        await expect(page.locator('.picker [data-popup]')).toHaveCount(0)
        await expect.poll(() => groupOf(page)).toBe('win')
        expect(await page.evaluate(() => window.panel.selectedGroup!.id)).toBe('dac')
      })

      test(`視窗 ${width}×${height} ${language}_總覽拖到畫面角落時名稱仍完整`, async ({ page }, info) => {
        await page.setViewportSize({ width, height })
        await page.evaluate((to) => {
          window.panel.updateSettings({ language: to })
          window.useView('overview', 'vertical')
        }, language)
        await declare(page)
        await arranged(page)
        await pick(page)
        for (const [x, y] of [[width - 4, height - 4], [4, height - 4], [width - 4, 60], [4, 60]] as const) {
          await page.mouse.move(x, y, { steps: 3 })
          await expect(ghost(page)).toBeInViewport({ ratio: 1 })
        }
        await page.screenshot({ path: info.outputPath('overview.png') })
        await page.keyboard.press('Escape')
        await expectClean(page)
        await page.mouse.up()
      })
    }
  }

  test('選擇列展開後取消_清單收回，焦點回到名稱', async ({ page }) => {
    await page.setViewportSize({ width: 620, height: 428 })
    await declare(page)
    await painted(page)
    await pick(page)
    await moveOver(page, page.locator('[data-opens=outputs]'))
    await expect(output(page, 'win')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(output(page, 'win')).toHaveCount(0)
    await expectClean(page)
    await expect(title(page)).toBeFocused()
    await page.mouse.up()
    await expect(page.getByRole('menu')).toHaveCount(0)
  })
})

test('清單與總覽超出畫面_停在邊緣時捲動，離開邊緣就停', async ({ page }) => {
  await page.setViewportSize({ width: 1180, height: 428 })
  await page.evaluate(() => {
    window.fakeCore.addManyOutputs()
    window.panel.selectGroup('ws')
  })
  await painted(page)
  const last = output(page, 'ws5')
  const list = page.locator('.list')
  await list.evaluate((one) => (one.scrollTop = 0))
  await expect(last).not.toBeInViewport()
  await pick(page, title(page, 'w1'))
  const box = (await list.boundingBox())!
  await page.mouse.move(box.x + 60, box.y + box.height - 20, { steps: 5 })
  await expect(last).toBeInViewport({ ratio: 1 })
  // 捲動後滑鼠沒有動，指著的仍要是現在滑鼠下的輸出
  await expect(last).toHaveAttribute('data-over', '')
  await page.mouse.move(box.x + 60, box.y + 6, { steps: 5 })
  await expect.poll(() => list.evaluate((one) => one.scrollTop)).toBe(0)
  await page.keyboard.press('Escape')
  await page.mouse.up()

  await page.evaluate(() => window.useView('overview'))
  await arranged(page)
  const view = page.locator('.view')
  await pick(page, title(page, 'w1').first())
  const area = (await view.boundingBox())!
  const top = await view.evaluate((one) => one.scrollTop)
  await page.mouse.move(area.x + 200, area.y + 6, { steps: 5 })
  await expect.poll(() => view.evaluate((one) => one.scrollTop)).toBeLessThan(Math.max(top, 1))
  await page.mouse.move(area.x + 200, area.y + area.height - 8, { steps: 5 })
  await expect.poll(() => view.evaluate((one) => one.scrollTop + one.clientHeight >= one.scrollHeight - 1)).toBe(true)
  await page.keyboard.press('Escape')
  await page.mouse.up()
})

test.describe('自己畫的排法', () => {
  /** 名稱用 `drag` 零件，另外畫出可以放下的格子；`careless` 時移除後不清除零件。 */
  const board = (careless = false) =>
    plainView({
      careless,
      before: `
        const shelf = document.createElement('div')
        shelf.style.cssText = 'display:flex;gap:8px;height:60px;flex:none'
        target.append(shelf)
        for (const { id, name } of host.groups) {
          const box = document.createElement('div')
          box.dataset.place = box.textContent = id
          box.style.width = '120px'
          shelf.append(box)
          host.parts.drop(box, { id })
        }
        window.placed = 0`,
      each: `
        label.dataset.name = id
        const image = document.createElement('img')
        image.src = 'data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><rect width="16" height="16"/></svg>'
        image.dataset.picture = id
        row.prepend(image)
        for (const one of [label, image]) stops.push(host.parts.drag(one, { id }).destroy)
        label.addEventListener('click', () => window.placed++)`,
    })
  const place = (page: Page, id: string) => page.locator(`[data-place=${id}]`)

  for (const source of ['name', 'picture']) {
    test(`用 drag 與 drop 零件_從${source === 'name' ? '名稱' : '圖片'}拖到自己畫的格子`, async ({ page }) => {
      await openWithViews(page, board())
      await declare(page)
      const sent = await recordRequests(page)
      await pick(page, page.locator(`[data-${source}=f1]`))
      const states = await page.locator('[data-place]').evaluateAll((all) => all.map((one) => [(one as HTMLElement).dataset.place, (one as HTMLElement).dataset.accepts]))
      expect(Object.fromEntries(states)).toEqual(MARKS)
      await moveOver(page, place(page, 'win'))
      await expect(place(page, 'win')).toHaveAttribute('data-over', '')
      await page.mouse.up()
      await expectClean(page)
      expect(await changes(sent)).toEqual([SET('two')])
      await expect.poll(() => groupOf(page)).toBe('win')
      expect(await page.evaluate(() => (window as unknown as { placed: number }).placed)).toBe(0)
    })
  }

  test('沒有宣告的推桿_drag 零件不作用', async ({ page }) => {
    await openWithViews(page, board())
    await declare(page)
    await moveOver(page, page.locator('[data-name=f2]'))
    await page.mouse.down()
    await moveOver(page, place(page, 'win'))
    await expectClean(page)
    await page.mouse.up()
  })

  test('拖曳時換掉忘記清除零件的排法_取消，之後的畫面照常拖曳', async ({ page }) => {
    await openWithViews(page, board(true))
    await declare(page)
    const sent = await recordRequests(page)
    await pick(page, page.locator('[data-name=f1]'))
    await moveOver(page, place(page, 'win'))
    await page.evaluate(() => window.useView('single'))
    await expect(output(page, 'win')).toBeVisible()
    await expectClean(page)
    await page.mouse.up()
    expect(await changes(sent)).toEqual([])
    await pick(page)
    await moveOver(page, output(page, 'win'))
    await page.mouse.up()
    expect(await changes(sent)).toEqual([SET('two')])
  })

  test('有外框的 group 零件與 controls 的名稱_不用另外寫就能拖曳', async ({ page }) => {
    await openWithViews(page, plainView({
      before: `
        for (const { id } of host.groups) {
          const box = document.createElement('div')
          box.style.cssText = 'width:300px;height:170px;float:left'
          target.append(box)
          host.parts.group(box, { id, framed: true })
        }
        target.style.display = 'block'`,
      each: `stops.push(host.parts.controls(label, { id, kind: 'title' }).destroy)
        label.dataset.name = id`,
    }))
    await declare(page)
    await painted(page)
    await pick(page, page.locator('[data-name=f1]'))
    expect(await marks(page, '.framed')).toEqual(MARKS)
    await moveOver(page, page.locator('.framed[data-group=win]'))
    await page.mouse.up()
    await expect.poll(() => groupOf(page)).toBe('win')
  })
})
