import type { Page } from '@playwright/test'
import { expect, outputButton, painted, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

async function openSettings(page: Page, name: string) {
  await page.locator('footer').getByRole('button', { name: '設定' }).click()
  await page.getByRole('tab', { name, exact: true }).click()
}

/** 展開有摘要的卡片。 */
const expand = (page: Page, name: string) => page.getByRole('tabpanel').locator('button[aria-expanded=false]', { hasText: name }).click()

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
  const labels = await page.getByRole('tabpanel').getByRole('switch').evaluateAll((all) => all.map((one) => one.getAttribute('aria-label')))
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
    await page.getByRole('spinbutton', { name: '滾輪與方向鍵每次調整' }).fill(typed)
    await page.keyboard.press('Enter')
    await expect.poll(async () => (await settingsOf(page)).step).toBe(stored)
    await page.keyboard.press('Escape')
    await panel.slider('f3').press('ArrowDown')
    await expect(panel.level('f3')).toHaveValue((-stored).toFixed(1))
  })
}

test('調整幅度清空_還原成目前的值', async ({ page }) => {
  await openSettings(page, '一般')
  const step = page.getByRole('spinbutton', { name: '滾輪與方向鍵每次調整' })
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
  test(`語言 ${language}_在排法頁用鍵盤改清單的位置，顯示目前的值並立即生效`, async ({ page }) => {
    await page.evaluate((to) => window.panel.updateSettings({ language: to }), language)
    await page.locator('[data-tour=settings]').press('Enter')
    await page.locator('[role=tab][aria-selected=true]').focus()
    for (let guard = 0; guard < 20 && (await page.locator('[data-page=layoutsPage]').getAttribute('aria-selected')) !== 'true'; guard++) {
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

test('還原排法與樣式的預設值_只清掉目前這一種，和預設相同時不能按', async ({ page }) => {
  await page.evaluate(() => window.panel.updateSettings({ layoutOptions: { 'soundfader.layouts/flow': { columns: '2' } } }))
  await openSettings(page, '排法')
  const pane = page.getByRole('tabpanel')
  const reset = pane.getByRole('button', { name: '還原' })
  await expect(reset).toBeDisabled()
  await pane.getByRole('group', { name: '清單放在' }).getByRole('button', { name: '右側' }).click()
  await reset.click()
  await expect(pane.getByRole('button', { name: '左側' })).toHaveAttribute('aria-pressed', 'true')
  await expect(reset).toBeDisabled()
  expect((await settingsOf(page)).layoutOptions).toEqual({ 'soundfader.layouts/list': {}, 'soundfader.layouts/flow': { columns: '2' } })

  await page.getByRole('tab', { name: '樣式', exact: true }).click()
  await pane.getByRole('switch', { name: '顯示刻度' }).click()
  await reset.click()
  await expect(pane.getByRole('switch', { name: '顯示刻度' })).toBeChecked()
  expect((await settingsOf(page)).styleOptions).toEqual({ 'soundfader.styles/inside': {} })
})

test('固定大小的樣式_排法頁不列出推桿高度，其他樣式顯示量到的高度', async ({ page }) => {
  await openSettings(page, '排法')
  const height = page.getByRole('spinbutton', { name: '推桿高度' })
  expect(Number(await height.inputValue())).toBeGreaterThan(100)
  await page.evaluate(() => window.useStyle('knob'))
  await expect(height).toHaveCount(0)
})

test('樣式的標題選項_預設是自動，改過後可以改回來', async ({ page, panel }) => {
  await openSettings(page, '樣式')
  const titles = page.getByLabel('推桿標題')
  await expect(titles).toHaveValue('auto')
  await titles.selectOption('圖示')
  const saved = async () => (await panel.core()).settings.styleOptions['soundfader.styles/inside'].title
  await expect.poll(saved).toBe('icon')
  await expect(panel.channel('f1').first().locator('[data-title-text]')).toHaveCount(0)
  await titles.selectOption('自動')
  await expect.poll(saved).toBe('auto')
})

test('外觀頁_只有視窗背景、輔助色與獨奏按鈕', async ({ page }) => {
  await openSettings(page, '外觀')
  const pane = page.getByRole('tabpanel')
  await expect(pane.locator('.card > .row:first-child .title')).toHaveText(['視窗背景', '輔助色', '顯示獨奏按鈕 (S)'])
})

test('AI 改動標示_展開後用選到的推桿示範，可以重播閃動', async ({ page, panel }) => {
  await openSettings(page, '一般')
  await expand(page, 'AI 改動標示')
  const demo = page.getByRole('tabpanel')
  await expect(panel.channel('f1')).toHaveCount(2)
  await demo.getByLabel('示範的推桿').selectOption({ label: 'System · Topping DAC' })
  await expect(panel.channel('f1')).toHaveCount(0)
  await expect(panel.channel('f2').first()).toContainText('AI')
  // 重播時從頭開始；比較開始的時間，不受電腦快慢影響
  const started = () => panel.channel('f2').first().locator('.tint').evaluate((tint) => Number(tint.getAnimations()[0].startTime))
  await expect.poll(started).toBeGreaterThan(0)
  const before = await started()
  await demo.getByRole('button', { name: '再播一次' }).click()
  await expect.poll(started).toBeGreaterThan(before)
  await demo.getByRole('button', { name: '不標示' }).click()
  await expect(panel.channel('f2').first().locator('.tag')).toHaveCount(0)
  await expect(demo.getByRole('button', { name: '再播一次' })).toBeDisabled()
})

test.describe('樣式的預覽', () => {
  test('更改推桿帽與刻度_預覽立即跟著變', async ({ page, panel }) => {
    await openSettings(page, '樣式')
    const cap = panel.slider('f1').first().locator('.cap')
    const before = await cap.evaluate((element) => getComputedStyle(element).height)
    await page.getByRole('button', { name: '細光線' }).click()
    await expect.poll(() => cap.evaluate((element) => getComputedStyle(element).height)).not.toBe(before)
    await page.getByRole('switch', { name: '顯示刻度' }).click()
    await expect(panel.channel('f1').first().locator('.ticks')).toHaveCount(0)
    await page.getByRole('button', { name: '音量表為主' }).click()
    // 固定用細線，選了也沒有作用
    await expect(page.getByRole('group', { name: '推桿帽' })).toHaveCount(0)
  })

  test('更改狀態特效_預覽切到靜音與過載，實際的推桿不變', async ({ page, panel }) => {
    await openSettings(page, '樣式')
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

  test('收合預覽_重新開啟後仍然收合', async ({ page, panel }) => {
    await openSettings(page, '樣式')
    await expect(panel.channel('f1').first()).toBeVisible()
    await page.getByRole('tabpanel').getByRole('button', { name: '預覽', exact: true }).click()
    await expect(panel.channel('f1')).toHaveCount(0)
    await page.getByRole('tab', { name: '外觀' }).click()
    await page.getByRole('tab', { name: '樣式', exact: true }).click()
    await expect(panel.channel('f1')).toHaveCount(0)
  })
})

test.describe('插件', () => {
  test('停用插件_狀態列與面板不再顯示，重新啟用後恢復', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await openSettings(page, 'Windows')
    const lamps = page.locator('footer').getByRole('img')
    await expect(lamps).toHaveCount(2)
    await expand(page, '狀態')
    const communications = page.getByRole('tabpanel').getByText('預設通訊裝置', { exact: true })
    await expect(communications).toBeVisible()
    await page.getByLabel('啟用').click()
    await expect(lamps).toHaveCount(1)
    // 停用後仍列在左側，才能重新啟用
    await expect(page.getByRole('tab', { name: 'Windows' })).toBeVisible()
    await expect(communications).toHaveCount(0)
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
    const items = page.getByRole('tabpanel').locator('.row', { has: page.getByRole('button', { name: /^重新顯示/ }) })
    await expand(page, '已隱藏')
    await expect(items).toHaveText([/麥克風\s*Topping DAC/])
    await page.getByRole('tab', { name: 'Windows' }).click()
    await expand(page, '已隱藏')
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
    await expand(page, '已隱藏')
    await expect(page.getByRole('tabpanel').locator('.row', { hasText: 'OBS' })).toHaveText([/OBS\s*喇叭 · 目前沒有使用/])
    await page.getByRole('button', { name: '重新顯示 OBS' }).click()
    await expect(page.getByRole('tabpanel').getByText('已隱藏')).toHaveCount(0)
  })

  test('隱藏的虛擬音效格式_所有裝置只列一次，重新顯示後選單就有', async ({ page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      void window.fakeCore.request('option.item.update', { id: 'windows/spatial-ws', item: 'dolby', hidden: true })
    })
    await openSettings(page, 'Windows')
    const items = page.getByRole('tabpanel').locator('.row', { has: page.getByRole('button', { name: /^重新顯示/ }) })
    await expand(page, '已隱藏')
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
    await openSettings(page, '加入插件')
    await page.getByRole('button', { name: '選擇資料夾…' }).click()
    // 加入後直接切到它的頁面
    await expect(page.getByRole('heading', { name: 'Mixer' })).toBeVisible()
  }

  async function enableExternal(page: Page) {
    await addExternal(page)
    await page.getByLabel('啟用').click()
    await page.getByRole('dialog').getByRole('button', { name: '啟用' }).click()
    await expect(page.getByRole('group', { name: '電平速度' })).toBeVisible()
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

  test('頁面清單_內建與自行加入分成兩段，內建的排法與樣式不另外列', async ({ page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.fakeCore.chosenAbilities = ['layouts']
    })
    await openSettings(page, '一般')
    const list = page.getByRole('tablist')
    const names = () => list.locator('.heading, .name').allTextContents()
    const above = ['一般', '外觀', '排法', '樣式', '快捷鍵', '插件 · 內建', 'Windows', 'Matrix']
    const below = ['加入插件', 'AI 工具', '關於']
    await expect.poll(names).toEqual([...above, ...below])
    await page.keyboard.press('Escape')

    await addExternal(page)
    await expect.poll(names).toEqual([...above, '插件 · 自行加入', 'Mixer', ...below])
    // 只有排法的插件沒有連線狀態
    await expect(list.getByRole('tab', { name: 'Mixer' }).locator('.dot')).toHaveCount(0)
    await expect(list.getByRole('tab', { name: 'Matrix' }).locator('.dot')).toHaveCount(1)
    // 方向鍵照畫面上的順序
    await list.getByRole('tab', { name: 'Windows' }).click()
    for (const name of ['Matrix', 'Mixer', '加入插件']) {
      await page.keyboard.press('ArrowDown')
      await expect(page.getByRole('heading', { name, level: 2 })).toBeVisible()
    }
  })

  test('排法頁_列出全部並標示使用中，和排法面板改的是同一份設定', async ({ page }) => {
    await openSettings(page, '排法')
    const layouts = page.getByRole('tabpanel').getByRole('group', { name: '排法' })
    await expect(layouts.getByRole('button')).toHaveText(['清單', '分頁', '依序排列', '自由擺放'])
    await expect(layouts.getByRole('button', { name: '清單' })).toHaveAttribute('aria-pressed', 'true')
    await layouts.getByRole('button', { name: '依序排列' }).click()
    await expect(layouts.getByRole('button', { name: '依序排列' })).toHaveAttribute('aria-pressed', 'true')
    await expect.poll(async () => (await settingsOf(page)).layout).toBe('soundfader.layouts/flow')
  })

  test('樣式頁_列出全部並標示使用中，選項跟著換', async ({ page }) => {
    await openSettings(page, '樣式')
    const pane = page.getByRole('tabpanel')
    const styles = pane.getByRole('group', { name: '樣式' })
    await expect(styles.getByRole('button')).toHaveText(['音量表在內', '分開', '音量表為主', '旋鈕'])
    await expect(styles.getByRole('button', { name: '音量表在內' })).toHaveAttribute('aria-pressed', 'true')
    await expect(pane.getByRole('group', { name: '推桿帽' })).toBeVisible()
    await styles.getByRole('button', { name: '旋鈕' }).click()
    await expect(pane.getByRole('group', { name: '推桿帽' })).toHaveCount(0)
    await pane.getByRole('group', { name: '狀態特效' }).getByRole('button', { name: '關' }).click()
    await expect(pane).toContainText('過載時只有音量表變紅。')
    await page.getByRole('tab', { name: '外觀' }).click()
    await page.getByRole('tab', { name: '樣式', exact: true }).click()
    await expect(pane.getByRole('button', { name: '旋鈕' })).toHaveAttribute('aria-pressed', 'true')
    await expect(pane.getByRole('group', { name: '狀態特效' }).getByRole('button', { name: '關' })).toHaveAttribute('aria-pressed', 'true')
  })

  for (const [code, reason] of [
    ['invalidParams', '這個資料夾不是插件'],
    ['unsupported', '版本不相容'],
    ['conflict', '請先停用'],
  ] as const) {
    test(`無法加入插件 ${code}_說明原因`, async ({ page }) => {
      await page.evaluate((to) => (window.fakeCore.chosenPlugin = to), code)
      await openSettings(page, '加入插件')
      await page.getByRole('button', { name: '選擇資料夾…' }).click()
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
    await expect(pane.getByText('48 kHz').first()).toBeVisible()
  })

  test('軟體離線_不顯示舊的值，仍可以更改設定', async ({ page }) => {
    await openSettings(page, 'Matrix')
    const pane = page.getByRole('tabpanel')
    await expand(page, '取樣率與延遲')
    await expand(page, '各輸出裝置')
    await expect(pane.getByText('48 kHz', { exact: true })).toBeVisible()
    await page.evaluate(() => window.fakeCore.setOffline(true))
    await expect(pane.getByText('48 kHz')).toHaveCount(0)
    await expect(page.getByText('執行中')).toHaveCount(0)
    await expect(page.getByRole('button', { name: '變更…' })).toBeEnabled()
  })

  test('插件的小工具_在它的頁面開關，狀態列立即改變；沒提供的插件沒有這一段', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await openSettings(page, 'Matrix')
    const footer = page.locator('footer')
    await expect(footer).not.toContainText('48 kHz')
    await page.getByRole('switch', { name: '取樣率與延遲' }).click()
    await expect(footer).toContainText('48 kHz')
    await page.getByRole('switch', { name: '取樣率與延遲' }).click()
    await expect(footer).not.toContainText('48 kHz')
    await page.getByRole('tab', { name: 'Windows' }).click()
    await expect(page.getByRole('tabpanel').getByText('狀態列的小工具')).toHaveCount(0)
  })

  test('用按鈕開啟的設定_套用才送出，被拒絕時說明原因並留在對話框', async ({ page }) => {
    await openSettings(page, 'Matrix')
    const open = () => page.getByRole('button', { name: '變更…' }).click()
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
    await page.getByRole('button', { name: '插件自己的視窗' }).click()
    expect(await page.evaluate(() => window.fakeCore.openedWindows)).toEqual(['external'])
  })

  test('切分聲音_每一段一列並寫出裝置名稱，指定後可以改回自動或全部重新判斷', async ({ page }) => {
    await openSettings(page, 'Matrix')
    await expand(page, '切分聲音')
    const parts = () =>
      page
        .getByRole('tabpanel')
        .locator('select')
        .evaluateAll((all) => all.map((one) => `${one.getAttribute('aria-label')} ${(one as HTMLSelectElement).selectedOptions[0].label}`))
    const detected = ['1 自動 (單聲道)', '2 自動 (未使用)', '3-4 自動 (立體聲)', '5 自動 (未使用)', '6 自動 (未使用)', '7 自動 (未使用)', '8 自動 (未使用)']
    const named = (all: string[]) => all.map((one) => `USB Audio ASIO 輸入 ${one}`)
    await expect.poll(parts).toEqual(named(detected))
    const again = page.getByRole('button', { name: '重新判斷' })
    await expect(again).toBeDisabled()
    const part = (name: string) => page.getByLabel(`USB Audio ASIO 輸入 ${name}`, { exact: true })
    // 放不下的不能選
    await expect(part('8').getByRole('option', { name: '立體聲' })).toBeDisabled()

    await part('1').selectOption('立體聲')
    await part('3-4').selectOption('單聲道')
    await expect.poll(async () => (await parts()).slice(0, 3)).toEqual(named(['1-2 立體聲', '3 單聲道', '4 自動 (單聲道)']))
    await part('1-2').selectOption({ label: '自動' })
    await expect.poll(async () => (await parts()).slice(0, 3)).toEqual(named([...detected.slice(0, 2), '3 單聲道']))
    await again.click()
    await expect.poll(parts).toEqual(named(detected))
  })
})

const PAGES = [
  ...['general', 'appearance', 'layoutsPage', 'stylesPage', 'aiPage', 'about', 'addPlugin'],
  ...['matrix', 'windows', 'external'].map((plugin) => `plugin:${plugin}`),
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
        if (width < 736) await page.locator('button[data-pages]').click()
        await page.locator(`[data-page="${name}"]`).click()
        // 內容最多的時候也要放得下
        await page.evaluate(() => {
          for (const card of document.querySelectorAll<HTMLElement>('[role=tabpanel] button[aria-expanded=false]')) card.click()
        })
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
  /** 標題的左緣與控制項的右緣都要在同一條線上。 */
  const lines = { title: new Set<number>(), control: new Set<number>() }
  for (const row of pane.querySelectorAll('.row')) {
    if (row.closest('[inert]')) continue
    lines.title.add(Math.round(row.querySelector('.title')!.getBoundingClientRect().left))
    const control = row.querySelector('.control')
    if (control) lines.control.add(Math.round(control.getBoundingClientRect().right))
  }
  for (const [name, places] of Object.entries(lines)) if (places.size > 1) problems.push(`${name} 沒有對齊：${[...places]}`)
  for (const element of pane.querySelectorAll<HTMLElement>('button, select, input, span, small, h2, h3')) {
    if (element.closest('[inert]')) continue
    if (element.getBoundingClientRect().right > right + 1) problems.push(`超出範圍：${element.innerText}`)
    if (element.matches('button') && element.scrollWidth > element.clientWidth + 1) {
      problems.push(`按鈕放不下文字：${element.innerText}`)
    }
  }
  return problems
}

test.describe('窄視窗的頁面清單', () => {
  test.use({ viewport: { width: 400, height: 428 } })

  test('放不下時上下淡出，選了就關上；Esc 與點外面只關清單', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await page.locator('[data-tour=settings]').click()
    const opener = page.getByRole('button', { name: '所有頁面' })
    const list = page.locator('nav')
    await expect(list).toBeHidden()
    await opener.click()
    await expect(page.getByRole('tab', { name: '一般' })).toBeFocused()
    await expect(list).toHaveAttribute('data-more-below', '')
    await expect(list).not.toHaveAttribute('data-more-above')
    await list.evaluate((one) => one.scrollTo(0, one.scrollHeight))
    await expect(list).toHaveAttribute('data-more-above', '')
    await expect(list).not.toHaveAttribute('data-more-below')
    await page.getByRole('tab', { name: '關於' }).click()
    await expect(list).toBeHidden()
    await expect(page.getByRole('heading', { name: '關於' })).toBeVisible()

    await opener.click()
    await page.keyboard.press('Escape')
    await expect(list).toBeHidden()
    await expect(opener).toBeFocused()
    await opener.click()
    await page.mouse.click(60, 200)
    await expect(list).toBeHidden()
    await page.keyboard.press('Escape')
    await expect(page.locator('[data-page]')).toHaveCount(0)
  })
})

/** 後面整片是 `behind` 這個顏色時，畫面上每一段文字的對比。 */
const contrasts = (page: Page, behind: number[]) =>
  page.evaluate((shown) => {
    const numbers = (color: string) => color.match(/[\d.]+/g)!.map(Number)
    const over = (color: string, under: number[]) => {
      const [r, g, b, alpha = 1] = numbers(color)
      return [r, g, b].map((one, index) => one * alpha + under[index] * (1 - alpha))
    }
    const light = (color: number[]) => {
      const [r, g, b] = color.map((one) => (one / 255 <= 0.04045 ? one / 255 / 12.92 : ((one / 255 + 0.055) / 1.055) ** 2.4))
      return 0.2126 * r + 0.7152 * g + 0.0722 * b
    }
    const { background } = window.panel.settings
    if (background.source === 'solid') throw new Error('純色看不到後面')
    // 視窗的底最多只透出一半
    const backdrop = over(`rgb(13 16 23 / ${(100 + background[background.source].dim) / 200})`, shown)
    const found: { text: string; contrast: number }[] = []
    const app = document.querySelector('.app')!
    const walker = document.createTreeWalker(app, NodeFilter.SHOW_TEXT)
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const element = node.parentElement!
      const text = node.textContent!.trim()
      if (!text || !element.checkVisibility({ checkOpacity: true }) || element.closest(':disabled, option')) continue
      let under = backdrop
      const chain: Element[] = []
      for (let one: Element | null = element; one && one !== app; one = one.parentElement) chain.unshift(one)
      for (const one of chain) under = over(getComputedStyle(one).backgroundColor, under)
      const [bright, dark] = [light(over(getComputedStyle(element).color, under)), light(under)].sort((a, b) => b - a)
      found.push({ text, contrast: (bright + 0.05) / (dark + 0.05) })
    }
    return found
  }, behind)

/** 0.3.0 的「一致」與「分層」，更新後的畫面要相同。 */
const USED_BEFORE = [{ content: 0, card: 8, button: 12 }, { content: -25, card: -25, button: -35 }]

test('預設的壓暗配純白背景_主畫面與設定頁的文字對比至少 4.5', async ({ page }) => {
  await page.evaluate(() => window.fakeCore.setWindows(true))
  const check = async () => {
    for (const source of ['mica', 'acrylic', 'image'] as const) {
      for (const layers of USED_BEFORE) {
        await page.evaluate((to) => window.panel.updateSettings({ background: to }), { source, layers })
        const texts = await contrasts(page, [255, 255, 255])
        expect(texts.length).toBeGreaterThan(20)
        expect(texts.filter(({ contrast }) => contrast < 4.5), `${source} ${JSON.stringify(layers)}`).toEqual([])
      }
    }
  }
  await check()
  await openSettings(page, '一般')
  await check()
})

test('壓暗調到最低_後面是深色或淺色時，兩種深淺的文字都看得見', async ({ page }) => {
  const check = async () => {
    for (const layers of USED_BEFORE) {
      await page.evaluate((to) => window.panel.updateSettings({ background: { source: 'acrylic', acrylic: { dim: 20 }, layers: to } }), layers)
      for (const behind of [[34, 66, 92], [232, 226, 218]]) {
        const texts = await contrasts(page, behind)
        expect(texts.filter(({ contrast }) => contrast < 2.4), `${JSON.stringify(layers)} ${behind}`).toEqual([])
      }
    }
  }
  await check()
  await openSettings(page, '一般')
  await check()
})

test('區塊深淺三條都在兩端_預設的壓暗配純白或純黑背景，主畫面的文字對比至少 4.5，外觀頁至少 3', async ({ page }) => {
  const lowest = async () => {
    const found: number[] = []
    for (const source of ['mica', 'acrylic', 'image'] as const) {
      for (const value of [-60, 12]) {
        await page.evaluate((to) => window.panel.updateSettings({ background: to }), { source, layers: { content: value, card: value, button: value } })
        for (const behind of [[255, 255, 255], [0, 0, 0]]) found.push(...(await contrasts(page, behind)).map(({ contrast }) => contrast))
      }
    }
    return Math.min(...found)
  }
  expect(await lowest()).toBeGreaterThanOrEqual(4.5)
  await openSettings(page, '外觀')
  expect(await lowest()).toBeGreaterThanOrEqual(3)
})

const colorOf = (page: Page, selector: string) => page.locator(selector).first().evaluate((one) => getComputedStyle(one).backgroundColor)

test('背景透出來時_外框直接是視窗的底，內容區疊上設定的顏色；純色時不能調整深淺', async ({ page }) => {
  const NONE = 'rgba(0, 0, 0, 0)'
  await openSettings(page, '外觀')
  const content = page.getByRole('slider', { name: '內容區' })
  await expect(content).toHaveCount(0)
  await page.getByRole('button', { name: '壓克力' }).click()
  await page.getByRole('slider', { name: '壓暗' }).fill('20')
  await expect(page.locator('.backdrop')).toHaveCSS('background-color', 'rgba(13, 16, 23, 0.6)')
  await expect(content).toHaveValue('-25')
  for (const [value, color] of [['-25', 'rgba(13, 16, 23, 0.25)'], ['12', 'rgba(150, 172, 214, 0.12)'], ['0', 'rgba(150, 172, 214, 0)']]) {
    await content.fill(value)
    for (const side of ['.app > header', '.app > footer', '.settings nav']) expect(await colorOf(page, side), `${value} ${side}`).toBe(NONE)
    expect(await colorOf(page, '.settings [role=tabpanel]')).toBe(color)
  }
  await page.keyboard.press('Escape')
  expect(await colorOf(page, '.list')).toBe(NONE)
  await page.evaluate(() => window.panel.updateSettings({ background: { layers: { content: -50 } } }))
  await expect.poll(() => colorOf(page, 'main .frame')).toBe('rgba(13, 16, 23, 0.5)')
  await page.evaluate(() => window.panel.updateSettings({ background: { source: 'solid' } }))
  await expect.poll(() => colorOf(page, 'main .frame')).toBe('rgba(0, 0, 0, 0.18)')
})

test('區塊深淺的三個數值_各自只改變自己的那一層', async ({ page }) => {
  await page.evaluate(() => window.panel.updateSettings({ background: { source: 'acrylic' } }))
  const look = async () => {
    await painted(page)
    return Promise.all(['main .frame', '[data-channel=f1] .strip', '[data-channel=f1] button:text-is("M")'].map((one) => colorOf(page, one)))
  }
  const usual = ['rgba(13, 16, 23, 0.25)', 'rgba(20, 25, 36, 0.25)', 'rgba(32, 40, 56, 0.35)']
  expect(await look()).toEqual(usual)
  for (const [index, layer] of ['content', 'card', 'button'].entries()) {
    await page.evaluate((one) => window.panel.updateSettings({ background: { layers: { [one]: 10 } } }), layer)
    expect(await look(), layer).toEqual(usual.with(index, 'rgba(150, 172, 214, 0.1)'))
    await page.evaluate(() => window.panel.updateSettings({ background: { layers: { content: -25, card: -25, button: -35 } } }))
  }
})

test('拖動區塊深淺_整個視窗立即改變，放開才存一次；還原後不能再還原', async ({ page }) => {
  await page.evaluate(() => window.panel.updateSettings({ background: { source: 'acrylic' } }))
  await openSettings(page, '外觀')
  const slider = page.getByRole('slider', { name: '內容區' })
  const reset = page.getByRole('button', { name: '還原預設值' })
  await expect(reset).toBeDisabled()
  await slider.scrollIntoViewIfNeeded()
  const sent = await recordRequests(page)
  const saved = async () => (await sent.jsonValue()).filter(({ method }) => method === 'settings.update').map(({ params }) => params)
  const color = () => colorOf(page, '.settings [role=tabpanel]')
  const { x, y, width, height } = (await slider.boundingBox())!
  await page.mouse.move(x + width * 0.49, y + height / 2)
  await page.mouse.down()
  const seen = new Set<string>()
  for (const at of [0.4, 0.3, 0.2, 0.1]) {
    await page.mouse.move(x + width * at, y + height / 2)
    await painted(page)
    seen.add(await color())
  }
  expect(seen.size).toBe(4)
  await expect(page.getByRole('spinbutton', { name: '內容區' })).toHaveValue(await slider.inputValue())
  await page.mouse.move(x - 40, y + height / 2)
  expect(await saved()).toEqual([])
  await page.mouse.up()
  expect(await saved()).toEqual([{ background: { layers: { content: -60 } } }])
  expect((await settingsOf(page)).background.layers).toEqual({ content: -60, card: -25, button: -35 })
  await expect.poll(color).toBe('rgba(13, 16, 23, 0.6)')
  await reset.click()
  await expect.poll(color).toBe('rgba(13, 16, 23, 0.25)')
  await expect(reset).toBeDisabled()
  expect((await settingsOf(page)).background.layers).toEqual({ content: -25, card: -25, button: -35 })
})

test('拖到一半離開設定_存成當時看到的深淺，主畫面相同', async ({ page }) => {
  await page.evaluate(() => window.panel.updateSettings({ background: { source: 'acrylic' } }))
  await openSettings(page, '外觀')
  const slider = page.getByRole('slider', { name: '內容區' })
  await slider.scrollIntoViewIfNeeded()
  const { x, y, height } = (await slider.boundingBox())!
  await page.mouse.move(x + 60, y + height / 2)
  await page.mouse.down()
  await page.mouse.move(x - 40, y + height / 2)
  await expect.poll(() => colorOf(page, '.settings [role=tabpanel]')).toBe('rgba(13, 16, 23, 0.6)')
  await page.keyboard.press('Escape')
  await expect.poll(() => colorOf(page, 'main .frame')).toBe('rgba(13, 16, 23, 0.6)')
  expect((await settingsOf(page)).background.layers.content).toBe(-60)
})

test.describe('關閉視窗', () => {
  const close = (page: Page) => page.locator('header').getByRole('button', { name: '關閉' }).click()
  const keepInTray = (page: Page) => page.evaluate(() => window.panel.updateSettings({ closeToTray: true }))

  test('沒有改過設定_直接結束，不必說明', async ({ page }) => {
    await close(page)
    expect(await page.evaluate(() => window.left)).toBe('quit')
    await expect(page.getByRole('dialog')).toHaveCount(0)
  })

  test('第一次縮到系統匣_先說明會留在系統匣，之後不再說明', async ({ page }) => {
    await keepInTray(page)
    await close(page)
    await expect(page.getByRole('dialog')).toContainText('點系統匣的圖示就能再打開')
    expect(await page.evaluate(() => window.left)).toBeUndefined()
    await page.keyboard.press('Enter')
    expect(await page.evaluate(() => window.left)).toBe('tray')
    await close(page)
    await expect(page.getByRole('dialog')).toHaveCount(0)
  })

  test('說明改成結束程式_存成關閉就結束', async ({ page }) => {
    await keepInTray(page)
    await close(page)
    await page.getByRole('button', { name: '改成結束程式' }).click()
    expect(await page.evaluate(() => window.left)).toBe('quit')
    expect((await settingsOf(page)).closeToTray).toBe(false)
  })

  test('在設定頁看說明時按 Esc_只關閉說明', async ({ page }) => {
    await keepInTray(page)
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
    const field = (name: string) => page.getByRole('spinbutton', { name })
    const type = async (name: string, value: string) => {
      await field(name).fill(value)
      await field(name).press('Enter')
    }
    await type('縮放', '150')
    await type('壓暗', '40')
    await type('模糊度', '12')
    await type('飽和度', '130')

    await page.evaluate(() => (window.fakeCore.chosenImage = new Error('壞檔')))
    await page.getByRole('button', { name: '選擇圖片…' }).click()
    await expect(page.getByRole('alert')).toContainText('無法開啟這張圖片。')
    expect((await rememberedOf(page)).image).toEqual({ name: '海邊.jpg' })
    expect((await settingsOf(page)).background.place.zoom).toBe(150)

    await page.evaluate(() => (window.fakeCore.chosenImage = '山.jpg'))
    await page.getByRole('button', { name: '選擇圖片…' }).click()
    await expect(field('縮放')).toHaveValue('100')
    await expect(page.getByRole('alert')).toHaveCount(0)
    expect((await settingsOf(page)).background.image).toEqual({ blur: 12, dim: 40, saturation: 130 })
  })

  test('放大後拖曳預覽與按方向鍵_背景跟著移動，還原後回到中央', async ({ page }) => {
    await page.evaluate(() => (window.fakeCore.chosenImage = '海邊.jpg'))
    await openSettings(page, '外觀')
    await page.getByRole('button', { name: '圖片', exact: true }).click()
    await page.getByRole('button', { name: '選擇圖片…' }).click()
    // 左上的顏色是 (190, 70, 60)，壓暗 65%；底最多透出一半，所以混入 82.5% 的底色
    expect(await colorAt(page, 5, 5)).toEqual([44, 25, 29])
    await page.getByRole('slider', { name: '縮放' }).fill('300')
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
    await page.getByRole('button', { name: '還原', exact: true }).click()
    expect((await rememberedOf(page)).image).toEqual({ name: '海邊.jpg' })
    expect((await settingsOf(page)).background.place).toMatchObject({ zoom: 100, x: 50, y: 50 })
  })

  test('使用 Mica_桌布對齊視窗在桌面上的位置', async ({ page }) => {
    await page.evaluate(() => window.panel.updateSettings({ background: { source: 'mica' } }))
    await expect(page.locator('.backdrop canvas')).toHaveCount(1)
    // 桌面 1920 × 1080 的中央是四種顏色的交界，視窗在 (100, 80)，所以交界在 (860, 460)
    await expect.poll(() => colorAt(page, 850, 450)).toEqual([31, 21, 27])
    expect(await colorAt(page, 870, 450)).toEqual([18, 26, 40])
    expect(await colorAt(page, 850, 470)).toEqual([19, 30, 30])
  })

  test('切換背景來源_每種各自記住調整', async ({ page }) => {
    await openSettings(page, '外觀')
    const dim = page.getByRole('slider', { name: '壓暗' })
    await page.getByRole('button', { name: 'Mica' }).click()
    await expect(dim).toHaveValue('80')
    await dim.fill('50')
    // 左上的顏色是 (190, 70, 60)，混入 75% 的底色 (13, 16, 23)
    await expect.poll(() => colorAt(page, 5, 5)).toEqual([57, 30, 32])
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
    await page.getByRole('slider', { name: '壓暗' }).fill('40')
    await expect(page.locator('.backdrop')).toHaveCSS('background-color', 'rgba(13, 16, 23, 0.7)')
    await expect(page.getByLabel(/^(模糊度|飽和度)/)).toHaveCount(0)
    for (const under of ['html', 'body', '.app']) {
      await expect(page.locator(under)).toHaveCSS('background-color', 'rgba(0, 0, 0, 0)')
    }
  })
})
