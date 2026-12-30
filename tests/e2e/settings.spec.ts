import type { Page } from '@playwright/test'
import { expect, outputButton, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

async function openSettings(page: Page, name: string) {
  await page.locator('footer').getByRole('button', { name: '設定' }).click()
  await page.getByRole('tab', { name, exact: true }).click()
}

const settingsOf = (page: Page) =>
  page.evaluate(async () => (await window.fakeCore.request('state.get', {})).settings)
const rememberedOf = (page: Page) =>
  page.evaluate(async () => (await window.fakeCore.request('state.get', {})).remembered)

test('按齒輪進入設定_按 Esc 或返回回到面板', async ({ page, panel }) => {
  const gear = page.locator('footer').getByRole('button', { name: '設定' })
  await gear.click()
  await expect(page.getByRole('heading', { name: '一般' })).toBeVisible()
  await expect(panel.channel('f1')).toHaveCount(0)
  // 切換畫面的按鈕在設定頁沒有作用，所以不顯示
  await expect(page.getByRole('button', { name: '依序排列' })).toBeHidden()
  await page.keyboard.press('Escape')
  await expect(panel.channel('f1')).toBeVisible()
  await gear.click()
  await page.getByRole('button', { name: '返回' }).click()
  await expect(panel.channel('f1')).toBeVisible()
})

for (const view of ['single', 'overview'] as const) {
  test(`檢視是 ${view} 時開啟設定_狀態列只留編輯、設定與訊息`, async ({ page }) => {
    await page.evaluate((to) => window.useView(to), view)
    await page.locator('footer').getByRole('button', { name: '設定' }).click()
    await expect(page.getByRole('heading', { name: '一般' })).toBeVisible()
    const shown = await page.locator('footer').getByRole('button').evaluateAll((all) => all.map((one) => one.getAttribute('aria-label')))
    expect(shown).toEqual(['編輯版面', '設定', '訊息'])
  })
}

test('關於_使用教學和上面的說明之間，間隔和其他段落相同', async ({ page }) => {
  await openSettings(page, '關於')
  const top = (name: string) => page.getByText(name, { exact: true }).evaluate((one) => one.closest('.field')!.getBoundingClientRect().top)
  const bottom = (selector: string) => page.locator(selector).last().evaluate((one) => one.getBoundingClientRect().bottom)
  const usual = (await top('更新方式')) - (await page.getByRole('group', { name: 'SoundFader' }).evaluate((one) => one.getBoundingClientRect().bottom))
  expect(Math.abs((await top('使用教學')) - (await bottom('.note')) - usual)).toBeLessThanOrEqual(1)
})

test('用方向鍵切換分頁_焦點跟著移動', async ({ page }) => {
  await openSettings(page, '一般')
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('tab', { name: '外觀' })).toBeFocused()
  await expect(page.getByRole('heading', { name: '外觀' })).toBeVisible()
  await page.keyboard.press('ArrowUp')
  await page.keyboard.press('ArrowUp')
  await expect(page.getByRole('tab', { name: '關於' })).toBeFocused()
})

test('更改語言_立即換成該語言並存到核心', async ({ page }) => {
  await openSettings(page, '一般')
  await page.getByLabel('語言').selectOption('en')
  await expect(page.getByRole('heading', { name: 'General' })).toBeVisible()
  expect((await settingsOf(page)).language).toBe('en')
})

test('開啟時隱藏到系統匣_預設關閉，在開機時自動啟動下面打開後存到核心', async ({ page }) => {
  await openSettings(page, '一般')
  const labels = await page.getByRole('tabpanel').getByRole('checkbox').evaluateAll((all) => all.map((one) => one.closest('.field')!.querySelector('span')!.firstChild!.textContent))
  expect(labels.slice(0, 2)).toEqual(['開機時自動啟動', '開啟時隱藏到系統匣'])
  const startHidden = page.getByLabel('開啟時隱藏到系統匣')
  await expect(startHidden).not.toBeChecked()
  await startHidden.check()
  expect((await settingsOf(page)).startHidden).toBe(true)
})

for (const [typed, stored] of [
  ['2.5', 2.5],
  ['99', 6],
  ['0', 0.1],
] as const) {
  test(`調整幅度輸入 ${typed}_存成 ${stored}`, async ({ page, panel }) => {
    await openSettings(page, '一般')
    await page.getByLabel('滾輪、方向鍵').fill(typed)
    await page.keyboard.press('Enter')
    await expect.poll(async () => (await settingsOf(page)).step).toBe(stored)
    await page.keyboard.press('Escape')
    await panel.slider('f3').press('ArrowDown')
    await expect(panel.level('f3')).toHaveValue((-stored).toFixed(1))
  })
}

test('調整幅度清空_還原成目前的值', async ({ page }) => {
  await openSettings(page, '一般')
  const step = page.getByLabel('滾輪、方向鍵')
  await step.fill('')
  await step.press('Enter')
  await expect(step).toHaveValue('1')
})

/** 清單的左緣是不是在主畫面右邊。 */
const isListOnRight = (page: Page) =>
  page.evaluate(() => document.querySelector('.list')!.getBoundingClientRect().left > document.querySelector('main')!.getBoundingClientRect().left)

for (const [language, name, right] of [
  ['zh-TW', '清單放在', '右側'],
  ['zh-CN', '清单放在', '右侧'],
  ['ja', '一覧の位置', '右側'],
  ['en', 'List position', 'Right'],
] as const) {
  test(`語言 ${language}_在內建排法的插件頁用鍵盤改清單位置，顯示目前的值並立即生效`, async ({ page }) => {
    await page.evaluate((to) => window.panel.updateSettings({ language: to }), language)
    await page.locator('[data-tour=settings]').press('Enter')
    await page.locator('[role=tab][aria-selected=true]').focus()
    for (let guard = 0; guard < 20 && (await page.locator('[data-page="plugin:soundfader.layouts"]').getAttribute('aria-selected')) !== 'true'; guard++) {
      await page.keyboard.press('ArrowDown')
    }
    const position = page.getByRole('tabpanel').getByRole('group', { name, exact: true })
    await expect(position.getByRole('button').first()).toHaveAttribute('aria-pressed', 'true')
    const wanted = position.getByRole('button', { name: right, exact: true })
    for (let guard = 0; guard < 40 && !(await wanted.evaluate((one) => one === document.activeElement)); guard++) {
      await page.keyboard.press('Tab')
    }
    await expect(wanted).toBeFocused()
    await page.keyboard.press('Enter')
    await expect(wanted).toHaveAttribute('aria-pressed', 'true')
    await page.keyboard.press('Escape')
    await expect(page.locator('.list')).toBeVisible()
    expect(await isListOnRight(page)).toBe(true)
    expect((await settingsOf(page)).layoutOptions).toEqual({ 'soundfader.layouts/list': { side: 'right' } })
  })
}

test('在插件頁更改清單位置_回到面板就換了擺法', async ({ page }) => {
  expect(await isListOnRight(page)).toBe(false)
  await openSettings(page, '基本排法')
  await page.getByRole('button', { name: '右側', exact: true }).click()
  await page.keyboard.press('Escape')
  await expect(page.locator('.list')).toBeVisible()
  expect(await isListOnRight(page)).toBe(true)
})

test('標題沒有設定過_顯示為自動，改過後可以改回來', async ({ page, panel }) => {
  await openSettings(page, '外觀')
  const titles = page.getByRole('group', { name: '標題' })
  const chosen = titles.locator('[aria-pressed=true]')
  await expect(chosen).toHaveText('自動')
  await titles.getByRole('button', { name: '兩者' }).click()
  await expect.poll(async () => (await panel.core()).settings.title).toBe('both')
  await titles.getByRole('button', { name: '自動' }).click()
  await expect(chosen).toHaveText('自動')
  await expect.poll(async () => (await panel.core()).settings.title).toBeNull()
})

test('外觀頁_只有視窗背景、輔助色、標題與獨奏按鈕', async ({ page }) => {
  await openSettings(page, '外觀')
  const pane = page.getByRole('tabpanel')
  await expect(pane.getByRole('heading', { level: 3 })).toHaveText(['視窗背景', '輔助色', '標題'])
  await expect(pane.getByRole('checkbox')).toHaveCount(1)
  await expect(pane.getByRole('button', { name: '預覽' })).toHaveCount(0)
})

test.describe('樣式的預覽', () => {
  test('更改推桿帽與刻度_預覽立即跟著變', async ({ page, panel }) => {
    await openSettings(page, '基本樣式')
    const cap = panel.slider('f1').first().locator('.cap')
    const before = await cap.evaluate((element) => getComputedStyle(element).height)
    await page.getByRole('button', { name: '細光線' }).click()
    await expect.poll(() => cap.evaluate((element) => getComputedStyle(element).height)).not.toBe(before)
    await page.getByLabel('顯示刻度').uncheck()
    await expect(panel.channel('f1').first().locator('.ticks')).toHaveCount(0)
    await page.getByRole('button', { name: '音量表為主' }).click()
    // 固定用細線，選了也沒有作用
    await expect(page.getByRole('heading', { name: '推桿帽' })).toHaveCount(0)
  })

  test('更改狀態特效_預覽切到靜音與過載，實際的推桿不變', async ({ page, panel }) => {
    await openSettings(page, '基本樣式')
    const master = panel.channel('dac').first()
    await expect(master).not.toHaveAttribute('data-overload')
    await page.getByRole('button', { name: '簡約' }).click()
    await expect(master).toHaveAttribute('data-overload')
    await expect(panel.channel('f1').first().getByRole('button', { name: '靜音', includeHidden: true })).toHaveAttribute(
      'aria-pressed',
      'true',
    )
    await expect(page.getByText('過載時只顯示紅框與紅字，沒有動畫。')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(panel.channel('f1').getByRole('button', { name: '靜音' })).toHaveAttribute('aria-pressed', 'false')
    await expect(panel.channel('dac')).not.toHaveAttribute('data-overload')
  })

  test('窄視窗捲到最下面_預覽仍在上方且只有橫向推桿', async ({ page }) => {
    await page.setViewportSize({ width: 400, height: 640 })
    await openSettings(page, '基本樣式')
    await page.getByRole('button', { name: '簡約' }).scrollIntoViewIfNeeded()
    await expect(page.getByRole('button', { name: '預覽' })).toBeInViewport()
    await expect(page.locator('.strips')).toBeHidden()
    await page.getByRole('button', { name: '預覽' }).click()
    await expect(page.locator('[data-row]')).toHaveCount(0)
  })
})

test.describe('插件', () => {
  test('停用插件_狀態列與面板不再顯示，重新啟用後恢復', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await openSettings(page, 'Windows')
    const lamps = page.locator('footer').getByRole('img')
    await expect(lamps).toHaveCount(2)
    await expect(page.getByText('預設通訊裝置')).toBeVisible()
    await page.getByLabel('啟用').click()
    await expect(lamps).toHaveCount(1)
    // 停用後仍列在左側，才能重新啟用
    await expect(page.getByRole('tab', { name: 'Windows' })).toBeVisible()
    await expect(page.getByText('預設通訊裝置')).toHaveCount(0)
    await page.keyboard.press('Escape')
    await expect(outputButton(page, 'Topping DAC')).toBeVisible()
    await expect(outputButton(page, '喇叭')).toHaveCount(0)
    await openSettings(page, 'Windows')
    await page.getByLabel('啟用').click()
    await expect(lamps).toHaveCount(2)
    await page.keyboard.press('Escape')
    await expect(outputButton(page, '喇叭')).toBeVisible()
  })

  test('隱藏的程式與群組_列在各自的插件並可重新顯示', async ({ page, panel }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      const hide = (method: 'fader.update' | 'group.update', id: string) =>
        window.fakeCore.request(method, { id, hidden: true })
      return Promise.all([hide('fader.update', 'w3'), hide('group.update', 'ws2'), hide('fader.update', 'f1')])
    })
    await openSettings(page, 'Matrix')
    const items = page.locator('[role=tabpanel] li')
    await expect(items).toHaveText([/麥克風\s*Topping DAC/])
    await page.getByRole('tab', { name: 'Windows' }).click()
    // 只隱藏這一支，其他裝置的 Steam 仍顯示
    await expect(items).toHaveText([/耳機\s*輸出/, /Steam\s*喇叭/, /OBS\s*喇叭/])
    await page.getByRole('button', { name: '重新顯示 Steam' }).click()
    await page.getByRole('button', { name: '重新顯示 耳機' }).click()
    await expect(items).toHaveCount(1)
    await page.keyboard.press('Escape')
    await outputButton(page, '耳機').click()
    await expect(panel.channel('w7')).toBeVisible()
  })

  test('隱藏的程式沒在執行_標示目前沒有使用，仍可重新顯示', async ({ page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.fakeCore.setStopped('ws', true)
    })
    await openSettings(page, 'Windows')
    await expect(page.locator('[role=tabpanel] li')).toHaveText([/OBS\s*喇叭 · 目前沒有使用/])
    await page.getByRole('button', { name: '重新顯示 OBS' }).click()
    await expect(page.locator('[role=tabpanel] li')).toHaveCount(0)
  })

  test('隱藏的虛擬音效格式_所有裝置只列一次，重新顯示後選單就有', async ({ page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      void window.fakeCore.request('option.item.update', { id: 'windows/spatial-ws', item: 'dolby', hidden: true })
    })
    await openSettings(page, 'Windows')
    const items = page.locator('[role=tabpanel] li')
    await expect(items.last()).toHaveText(/Dolby Atmos for Headphones\s*虛擬音效 · 來自 Dolby Access/)
    await page.getByRole('button', { name: '重新顯示 Dolby Atmos for Headphones' }).click()
    await expect(items.filter({ hasText: 'Dolby' })).toHaveCount(0)
    await page.keyboard.press('Escape')
    await outputButton(page, '喇叭').click()
    await page.getByRole('button', { name: /^虛擬音效/ }).click()
    await expect(page.getByRole('menuitemradio', { name: 'Dolby Atmos for Headphones' })).toBeVisible()
  })

  async function addExternal(page: Page) {
    await page.evaluate(() => (window.fakeCore.chosenPlugin = 'Mixer'))
    await openSettings(page, '＋ 加入插件')
    await page.getByRole('button', { name: '＋ 加入外部插件…' }).click()
    // 加入後直接切到它的頁面
    await expect(page.getByRole('heading', { name: 'Mixer' })).toBeVisible()
  }

  async function enableExternal(page: Page) {
    await addExternal(page)
    await page.getByLabel('啟用').click()
    await page.getByRole('dialog').getByRole('button', { name: '啟用' }).click()
    await expect(page.getByLabel('電平速度')).toBeVisible()
  }

  test('啟用外部插件_先提醒並同意才啟用，停用與移除不必確認', async ({ page }) => {
    await addExternal(page)
    const pane = page.getByRole('tabpanel')
    await expect(pane).toContainText('外部插件 · 0.1.0')
    const enabled = () =>
      page.evaluate(async () => (await window.fakeCore.request('state.get', {})).plugins.external.enabled)

    // 按 Enter 或 Esc 都不會啟用
    for (const key of ['Enter', 'Escape']) {
      await page.getByLabel('啟用').click()
      await expect(page.getByRole('dialog')).toContainText('SoundFader 無法限制它')
      await page.keyboard.press(key)
      await expect(page.getByRole('dialog')).toHaveCount(0)
      await expect(page.getByLabel('啟用')).not.toBeChecked()
      expect(await enabled()).toBe(false)
    }
    await page.getByLabel('啟用').click()
    await page.getByRole('dialog').getByRole('button', { name: '啟用' }).click()
    await expect(page.getByLabel('啟用')).toBeChecked()
    await page.getByLabel('啟用').click()
    await expect(page.getByLabel('啟用')).not.toBeChecked()
    await pane.getByRole('button', { name: '刪除' }).click()
    await expect(page.getByRole('tab', { name: 'Mixer' })).toHaveCount(0)
    await expect(page.getByRole('heading', { name: '加入插件' })).toBeVisible()
    // 內建插件不能移除
    await page.getByRole('tab', { name: 'Matrix' }).click()
    await expect(pane.getByRole('button', { name: '刪除' })).toHaveCount(0)
  })

  test('插件清單_內建與自行加入分成兩段並標示能力，沒有自行加入的不顯示第二段', async ({ page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.fakeCore.chosenAbilities = ['device', 'layouts']
    })
    await openSettings(page, '基本排法')
    const list = page.getByRole('tablist')
    const builtin = ['插件 · 內建', 'Windows裝置', 'Matrix裝置', '基本排法排法', '基本樣式樣式']
    const names = () => list.locator('.heading, [data-page^="plugin:"]').allTextContents()
    await expect.poll(async () => (await names()).map((text) => text.trim())).toEqual(builtin)
    // 只有排法的插件沒有連線狀態
    await expect(list.getByRole('tab', { name: '基本排法' }).getByRole('img')).toHaveCount(0)
    await expect(page.locator('footer').getByRole('img')).toHaveCount(2)
    await page.keyboard.press('Escape')

    await addExternal(page)
    await expect.poll(async () => (await names()).map((text) => text.trim())).toEqual([
      ...builtin,
      '插件 · 自行加入',
      'Mixer裝置、排法',
    ])
    // 方向鍵照畫面上的順序
    await list.getByRole('tab', { name: 'Windows' }).click()
    for (const name of ['Matrix', '基本排法', '基本樣式', 'Mixer']) {
      await page.keyboard.press('ArrowDown')
      await expect(page.getByRole('heading', { name, level: 2 })).toBeVisible()
    }
  })

  test('插件頁的排法_列出它提供的並標示使用中，和排法面板改的是同一份設定', async ({ page }) => {
    await openSettings(page, '基本排法')
    const pane = page.getByRole('tabpanel')
    await expect(pane).toContainText('內建 · 排法')
    await expect(pane.locator('.layouts > button')).toHaveText(['清單', '分頁', '依序排列', '自由擺放'])
    await expect(pane.getByRole('button', { name: '清單', exact: true })).toHaveAttribute('aria-pressed', 'true')
    await pane.getByRole('button', { name: '依序排列', exact: true }).click()
    await expect(pane.getByRole('button', { name: '依序排列', exact: true })).toHaveAttribute('aria-pressed', 'true')
    await expect.poll(async () => (await settingsOf(page)).layout).toBe('soundfader.layouts/flow')
    await pane.getByLabel('啟用').click()
    await expect(pane.locator('.layouts')).toHaveCount(0)
  })

  test('插件頁的樣式_列出它提供的並標示使用中，選項與預覽跟著換', async ({ page, panel }) => {
    await openSettings(page, '基本樣式')
    const pane = page.getByRole('tabpanel')
    await expect(pane).toContainText('內建 · 樣式')
    const styles = pane.getByRole('group', { name: '推桿樣式' })
    await expect(styles.getByRole('button')).toHaveText(['音量表在內', '分開', '音量表為主', '旋鈕'])
    await expect(styles.getByRole('button', { name: '音量表在內' })).toHaveAttribute('aria-pressed', 'true')
    await expect(pane.getByRole('group', { name: '推桿帽' })).toBeVisible()
    await styles.getByRole('button', { name: '旋鈕' }).click()
    await expect(pane.getByRole('group', { name: '推桿帽' })).toHaveCount(0)
    await pane.getByRole('group', { name: '狀態特效' }).getByRole('button', { name: '關' }).click()
    await expect(pane).toContainText('過載時只有音量表變紅。')
    await page.getByRole('tab', { name: '外觀' }).click()
    await page.getByRole('tab', { name: '基本樣式' }).click()
    await expect(pane.getByRole('button', { name: '旋鈕' })).toHaveAttribute('aria-pressed', 'true')
    await expect(pane.getByRole('group', { name: '狀態特效' }).getByRole('button', { name: '關' })).toHaveAttribute('aria-pressed', 'true')

    // 停用後推桿改用備用的樣式，仍然可以操作；設定保留
    await pane.getByLabel('啟用').click()
    await expect(styles).toHaveCount(0)
    await page.keyboard.press('Escape')
    await panel.slider('f1').press('ArrowUp')
    await expect.poll(() => panel.coreLevel('f1')).toBe(-11)
    expect((await settingsOf(page)).style).toBe('soundfader.styles/knob')
  })

  for (const [code, reason] of [
    ['invalidParams', '這個資料夾不是插件'],
    ['unsupported', '版本不相容'],
    ['conflict', '請先停用'],
  ] as const) {
    test(`無法加入插件 ${code}_說明原因`, async ({ page }) => {
      await page.evaluate((to) => (window.fakeCore.chosenPlugin = to), code)
      await openSettings(page, '＋ 加入插件')
      await page.getByRole('button', { name: '＋ 加入外部插件…' }).click()
      await expect(page.getByRole('alert')).toContainText(reason)
    })
  }

  test('插件多次當掉_說明原因並可重新啟動', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.setPluginState('matrix', 'failed'))
    await openSettings(page, 'Matrix')
    const pane = page.getByRole('tabpanel')
    await expect(pane).toContainText('已停止自動重啟')
    await pane.getByRole('button', { name: '重新啟動' }).click()
    await expect(pane).not.toContainText('已停止自動重啟')
    await expect(pane.getByText('48 kHz')).toBeVisible()
  })

  test('軟體離線_不顯示舊的值，仍可以更改設定', async ({ page }) => {
    await openSettings(page, 'Matrix')
    const pane = page.getByRole('tabpanel')
    await expect(pane.getByText('48 kHz')).toBeVisible()
    await page.evaluate(() => window.fakeCore.setOffline(true))
    await expect(pane.getByText('48 kHz')).toHaveCount(0)
    await expect(page.getByText('執行中')).toHaveCount(0)
    await expect(page.getByRole('button', { name: '連線設定…' })).toBeEnabled()
  })

  test('插件的小工具_在它的頁面開關，狀態列立即改變；沒提供的插件沒有這一段', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await openSettings(page, 'Matrix')
    const footer = page.locator('footer')
    await expect(footer).toContainText('48 kHz')
    await page.getByRole('checkbox', { name: '取樣率與延遲' }).click()
    await expect(footer).not.toContainText('48 kHz')
    await page.getByRole('checkbox', { name: '取樣率與延遲' }).click()
    await expect(footer).toContainText('48 kHz')
    await page.getByRole('tab', { name: 'Windows' }).click()
    await expect(page.getByRole('heading', { name: '狀態列的小工具' })).toHaveCount(0)
  })

  test('用按鈕開啟的設定_套用才送出，被拒絕時說明原因並留在對話框', async ({ page }) => {
    await openSettings(page, 'Matrix')
    const open = () => page.getByRole('button', { name: '連線設定…' }).click()
    const dialog = page.getByRole('dialog')
    const port = dialog.getByLabel('連接埠')
    await open()
    await expect(port).toHaveValue('6980')
    await port.fill('7000')
    await dialog.getByRole('button', { name: '取消' }).click()
    await open()
    await expect(port).toHaveValue('6980')

    await port.fill('1')
    await port.press('Enter')
    await expect(dialog.getByRole('alert')).toHaveText('這個連接埠不能使用')
    await port.fill('99999')
    await dialog.getByRole('button', { name: '套用' }).click()
    await expect(dialog).toHaveCount(0)
    await open()
    await expect(port).toHaveValue('65535')
  })

  test('設定的拉桿_位置等於目前的值，放開後才送出', async ({ page }) => {
    await enableExternal(page)
    const slider = page.getByRole('slider', { name: '前級增益' })
    const typed = page.getByRole('spinbutton', { name: '前級增益' })
    await expect(slider).toHaveValue(await typed.inputValue())
    const sent = await recordRequests(page)
    await slider.evaluate((one: HTMLInputElement) => {
      for (const value of ['0.25', '0.5']) {
        one.value = value
        one.dispatchEvent(new Event('input', { bubbles: true }))
      }
      one.dispatchEvent(new Event('change', { bubbles: true }))
    })
    await expect(typed).toHaveValue('0.5')
    const configured = (await sent.jsonValue()).filter(({ method }) => method === 'plugin.configure')
    expect(configured.map(({ params }) => (params as { values: object }).values)).toEqual([{ gain: 0.5 }])
  })

  test('直接列出的設定_改了就送出，不能接受時回到原本的值', async ({ page }) => {
    await enableExternal(page)
    await page.getByLabel('暫停電平').click()
    await page.getByRole('group', { name: '電平速度' }).getByRole('button', { name: '快', exact: true }).click()
    const gain = page.getByRole('spinbutton', { name: '前級增益' })
    // 對齊每一格的間隔
    await gain.fill('0.3')
    await gain.press('Enter')
    await expect(gain).toHaveValue('0.25')
    const name = page.getByLabel('引擎名稱')
    await name.fill('')
    await name.press('Enter')
    await expect(page.getByRole('alert')).toHaveText('插件不接受這個設定。')
    await expect(name).toHaveValue('Demo')
    const stored = await page.evaluate(async () => {
      const { plugins } = await window.fakeCore.request('state.get', {})
      return plugins.external.settings.flatMap(({ fields }) => fields.map(({ value }) => value))
    })
    expect(stored).toEqual([true, 'fast', 0.25, 'Demo'])
    await page.getByRole('button', { name: '開啟插件視窗' }).click()
    expect(await page.evaluate(() => window.fakeCore.openedWindows)).toEqual(['external'])
  })

  test('切分設定_切開、合併與改回自動，重新判斷後全部恢復', async ({ page }) => {
    await openSettings(page, 'Matrix')
    const split = page.getByRole('group', { name: 'ASIO64A.IN' })
    /** 每一段的編號與狀態；編號之間的符號不算。 */
    const parts = () =>
      split.locator('.part').evaluateAll((all) => all.map((one) => one.textContent!.replace(/[\s–]+/g, ' ').trim()))
    await expect.poll(parts).toEqual(['1 自動', '2 未使用', '3 4 自動', '5 未使用', '6 未使用', '7 未使用', '8 未使用'])

    await split.getByRole('button', { name: '在 3 與 4 之間切開' }).click()
    await split.getByRole('button', { name: '合併 1 與 2' }).click()
    await expect.poll(parts).toEqual(['1 2 指定', '3 指定', '4 指定', '5 未使用', '6 未使用', '7 未使用', '8 未使用'])

    await split.getByRole('button', { name: '指定' }).first().click()
    await expect.poll(async () => (await parts()).slice(0, 3)).toEqual(['1 自動', '2 未使用', '3 指定'])

    await split.getByRole('button', { name: '重新判斷' }).click()
    await expect.poll(async () => (await parts()).slice(0, 3)).toEqual(['1 自動', '2 未使用', '3 4 自動'])
  })
})

const PAGES = [
  ...['general', 'appearance', 'aiPage', 'about', 'addPlugin'],
  ...['matrix', 'windows', 'soundfader.layouts', 'external'].map((plugin) => `plugin:${plugin}`),
]

for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
  test(`語言 ${language}_各種寬度的設定頁都放得下`, async ({ page }) => {
    await page.evaluate((to) => {
      window.panel.updateSettings({ language: to })
      window.fakeCore.setWindows(true)
      window.fakeCore.setPluginState('windows', 'failed')
      Object.assign(window.fakeCore, { chosenPlugin: 'Mixer', chosenAbilities: ['device', 'layouts'] })
      void window.fakeCore.request('plugin.add', {})
      void window.fakeCore.request('plugin.enable', { id: 'external' })
      window.panel.updateSettings({ updateMode: 'auto' })
      window.fakeCore.setUpdate({ state: 'ready', version: '10.20.30', notes: '- 新功能' })
    }, language)
    await page.locator('footer button').nth(-2).click()
    for (const width of [400, 560, 900]) {
      await page.setViewportSize({ width, height: 640 })
      for (const name of PAGES) {
        await page.locator(`[data-page="${name}"]`).click()
        expect(await page.evaluate(findProblems), `${width} ${name}`).toEqual([])
      }
    }
  })
}

/** 找出超出設定頁、被切掉，或還沒代入參數的文字。 */
function findProblems() {
  const problems: string[] = []
  const pane = document.querySelector<HTMLElement>('[role=tabpanel]')!
  if (/\{\w+\}|undefined|\[object/.test(pane.innerText)) problems.push('有沒代入的文字')
  if (pane.scrollWidth > pane.clientWidth) problems.push('可以左右捲動')
  const right = pane.getBoundingClientRect().right
  for (const element of pane.querySelectorAll<HTMLElement>('button, select, input, span, small, h2, h3')) {
    if (element.closest('[inert]')) continue
    if (element.getBoundingClientRect().right > right + 1) problems.push(`超出範圍：${element.innerText}`)
    if (element.matches('button') && element.scrollWidth > element.clientWidth + 1) {
      problems.push(`按鈕放不下文字：${element.innerText}`)
    }
  }
  return problems
}

test.describe('關閉視窗', () => {
  const close = (page: Page) => page.locator('header').getByRole('button', { name: '關閉' }).click()

  test('第一次關閉_先說明會留在系統匣，之後不再說明', async ({ page }) => {
    await close(page)
    await expect(page.getByRole('dialog')).toContainText('點系統匣的圖示就能再打開')
    expect(await page.evaluate(() => window.left)).toBeUndefined()
    await page.keyboard.press('Enter')
    expect(await page.evaluate(() => window.left)).toBe('tray')
    await close(page)
    await expect(page.getByRole('dialog')).toHaveCount(0)
  })

  test('說明改成結束程式_存成關閉就結束', async ({ page }) => {
    await close(page)
    await page.getByRole('button', { name: '改成結束程式' }).click()
    expect(await page.evaluate(() => window.left)).toBe('quit')
    expect((await settingsOf(page)).closeToTray).toBe(false)
  })

  test('在設定頁看說明時按 Esc_只關閉說明', async ({ page }) => {
    await openSettings(page, '一般')
    await close(page)
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await expect(page.getByRole('heading', { name: '一般' })).toBeVisible()
    expect((await rememberedOf(page)).seen).not.toContain('tray')
  })
})

test.describe('背景', () => {
  /** 視窗上某一點的顏色；先隱藏面板，只看背景。 */
  async function colorAt(page: Page, x: number, y: number) {
    await page.locator('.app').evaluate((app) => {
      for (const child of app.children) if (!child.matches('.backdrop')) (child as HTMLElement).style.opacity = '0'
    })
    const image = await page.screenshot({ clip: { x, y, width: 1, height: 1 } })
    await page.locator('.app').evaluate((app) => {
      for (const child of app.children) (child as HTMLElement).style.opacity = ''
    })
    return page.evaluate(async (data) => {
      const bytes = Uint8Array.from(atob(data), (character) => character.charCodeAt(0))
      const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }))
      const context = new OffscreenCanvas(1, 1).getContext('2d')!
      context.drawImage(bitmap, 0, 0)
      return [...context.getImageData(0, 0, 1, 1).data].slice(0, 3)
    }, image.toString('base64'))
  }

  test('換圖片_只重設位置並保留其他調整，打不開時保留原本的圖片並提示', async ({ page }) => {
    await openSettings(page, '外觀')
    await page.getByRole('button', { name: '圖片', exact: true }).click()
    await expect(page.getByText('還沒選擇圖片')).toBeVisible()
    await page.evaluate(() => (window.fakeCore.chosenImage = '海邊.jpg'))
    await page.getByRole('button', { name: '選擇圖片…' }).click()
    await expect(page.getByText('海邊.jpg')).toBeVisible()
    await page.getByLabel(/^縮放/).fill('150')
    await expect(page.getByText('縮放 150%')).toBeVisible()
    await page.getByLabel(/^壓暗/).fill('40')
    await page.getByLabel(/^模糊度/).fill('12')
    await page.getByLabel(/^飽和度/).fill('130')

    await page.evaluate(() => (window.fakeCore.chosenImage = new Error('壞檔')))
    await page.getByRole('button', { name: '選擇圖片…' }).click()
    await expect(page.getByRole('alert')).toHaveText('無法開啟這張圖片。')
    expect((await rememberedOf(page)).image).toEqual({ name: '海邊.jpg' })
    expect((await settingsOf(page)).background.place.zoom).toBe(150)

    await page.evaluate(() => (window.fakeCore.chosenImage = '山.jpg'))
    await page.getByRole('button', { name: '選擇圖片…' }).click()
    await expect(page.getByText('縮放 100%')).toBeVisible()
    await expect(page.getByRole('alert')).toHaveCount(0)
    expect((await settingsOf(page)).background.image).toEqual({ blur: 12, dim: 40, saturation: 130 })
  })

  test('放大後拖曳預覽與按方向鍵_背景跟著移動，還原後回到中央', async ({ page }) => {
    await page.evaluate(() => (window.fakeCore.chosenImage = '海邊.jpg'))
    await openSettings(page, '外觀')
    await page.getByRole('button', { name: '圖片', exact: true }).click()
    await page.getByRole('button', { name: '選擇圖片…' }).click()
    // 左上的顏色是 (190, 70, 60)，壓暗 60%
    expect(await colorAt(page, 5, 5)).toEqual([84, 38, 38])
    await page.getByLabel(/^縮放/).fill('300')
    const position = page.getByRole('group', { name: '背景圖片位置' })
    const box = (await position.boundingBox())!
    await page.mouse.move(box.x + 150, box.y + 100)
    await page.mouse.down()
    // 往左上拖，看到右下的部分
    await page.mouse.move(box.x + 30, box.y + 20, { steps: 4 })
    await page.mouse.up()
    const moved = (await settingsOf(page)).background.place
    expect(moved.x).toBeGreaterThan(60)
    expect(moved.y).toBeGreaterThan(60)
    await position.press('ArrowRight')
    expect((await settingsOf(page)).background.place.x).toBeLessThan(moved.x)
    await page.getByRole('button', { name: '還原圖片調整' }).click()
    expect((await rememberedOf(page)).image).toEqual({ name: '海邊.jpg' })
    expect((await settingsOf(page)).background.place).toMatchObject({ zoom: 100, x: 50, y: 50 })
  })

  test('使用 Mica_桌布對齊視窗在桌面上的位置', async ({ page }) => {
    await page.evaluate(() => window.panel.updateSettings({ background: { source: 'mica' } }))
    await expect(page.locator('.backdrop canvas')).toHaveCount(1)
    // 桌面 1920 × 1080 的中央是四種顏色的交界，視窗在 (100, 80)，所以交界在 (860, 460)
    await expect.poll(() => colorAt(page, 850, 450)).toEqual([48, 27, 30])
    expect(await colorAt(page, 870, 450)).toEqual([22, 37, 56])
    expect(await colorAt(page, 850, 470)).toEqual([24, 45, 36])
  })

  test('切換背景來源_每種各自記住調整', async ({ page }) => {
    await openSettings(page, '外觀')
    const dim = page.getByLabel(/^壓暗/)
    await page.getByRole('button', { name: 'Mica' }).click()
    await expect(dim).toHaveValue('80')
    await dim.fill('50')
    // 左上的顏色是 (190, 70, 60)，一半混入底色 (13, 16, 23)
    await expect.poll(() => colorAt(page, 5, 5)).toEqual([102, 43, 42])
    await page.getByRole('button', { name: '壓克力' }).click()
    await expect(dim).toHaveValue('65')
    await page.getByRole('button', { name: 'Mica' }).click()
    await expect(dim).toHaveValue('50')
  })

  test('沒有桌布時使用 Mica_說明看起來和純色相近', async ({ page }) => {
    await page.evaluate(() => (window.fakeScenery.hasWallpaper = false))
    await openSettings(page, '外觀')
    await page.getByRole('button', { name: 'Mica' }).click()
    await expect(page.getByText('目前沒有桌布')).toBeVisible()
  })

  test('使用壓克力_網頁露出後面的系統效果，只能調整壓暗', async ({ page }) => {
    await openSettings(page, '外觀')
    await page.getByRole('button', { name: '壓克力' }).click()
    await page.getByLabel(/^壓暗/).fill('40')
    await expect(page.locator('.backdrop')).toHaveCSS('background-color', 'rgba(13, 16, 23, 0.4)')
    await expect(page.getByLabel(/^(模糊度|飽和度)/)).toHaveCount(0)
    for (const under of ['html', 'body', '.app']) {
      await expect(page.locator(under)).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)')
    }
  })
})
