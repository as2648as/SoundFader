/** 使用教學：步驟、位置、鍵盤，以及不改變使用者的設定。 */
import type { Page } from '@playwright/test'
import { plainStyle, styleModule, useExternalStyle } from './fake-styles.ts'
import { arranged, chooseLayout, expect, overview, painted, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

const card = (page: Page) => page.locator('[data-tour-step]')
const at = (page: Page, step: string) => page.locator(`[data-tour-step=${step}]`)
const press = (page: Page, name: string) => card(page).getByRole('button', { name, exact: true }).click()
const seen = (page: Page) => page.evaluate(async () => (await window.fakeCore.request('state.get', {})).remembered.seen)
const settings = (page: Page) => page.evaluate(async () => (await window.fakeCore.request('state.get', {})).settings)

async function start(page: Page) {
  await page.evaluate(() => window.fakeCore.startTour())
  await expect(card(page)).toBeVisible()
}

/** 圈住的目標；依畫面上的元件找，不靠教學自己的判斷。 */
const TARGETS: Record<string, string> = {
  fader: '.view [data-channel]:first-child',
  hide: '.view [data-channel]:first-child',
  outputs: '.list, [role=tablist]',
  view: 'footer [data-tour=view]',
  edit: 'footer button[aria-label="編輯版面"], footer button[aria-label="Edit layout"], footer button[aria-label="编辑布局"], footer button[aria-label="レイアウトを編集"]',
  settings: 'footer button[data-tour=settings]',
}

/** 目前這一步的位置哪裡不對。 */
async function problems(page: Page, { target, overlaps = false, focus = true }: { target?: string; overlaps?: boolean; focus?: boolean } = {}) {
  await arranged(page)
  const step = (await card(page).getAttribute('data-tour-step'))!
  return page.evaluate(
    ([selector, overlaps, focus]) => {
      const found: string[] = []
      const box = (element: Element) => element.getBoundingClientRect()
      const [app, card, ring] = ['.app', '[data-tour-step]', '.ring'].map((one) => document.querySelector(one)!)
      const [a, c, r] = [app, card, ring].map(box)
      const header = box(document.querySelector('header')!).bottom
      if (c.left < a.left || c.right > a.right || c.top < header || c.bottom > a.bottom) found.push('卡片超出視窗')
      if (card.scrollHeight > card.clientHeight + 1) found.push('卡片要捲動')
      for (const button of card.querySelectorAll('button')) if (button.scrollWidth > button.clientWidth + 1) found.push('按鈕被切掉')
      const covers = c.left < r.right && r.left < c.right && c.top < r.bottom && r.top < c.bottom
      if (covers && !overlaps) found.push('卡片蓋住目標')
      const targets = [...document.querySelectorAll(selector)].map(box).filter(({ width }) => width > 0)
      if (targets.length === 0) found.push('沒有目標')
      const near = (one: number, other: number) => Math.abs(one - other) <= 4.5
      const wanted = {
        left: Math.max(a.left + 2, Math.min(...targets.map((one) => one.left)) - 4),
        top: Math.max(header + 2, Math.min(...targets.map((one) => one.top)) - 4),
        right: Math.min(a.right - 2, Math.max(...targets.map((one) => one.right)) + 4),
        bottom: Math.min(a.bottom - 2, Math.max(...targets.map((one) => one.bottom)) + 4),
      }
      for (const side of ['left', 'top', 'right', 'bottom'] as const) {
        if (!near(r[side], wanted[side])) found.push(`外框的 ${side} 是 ${r[side]}，應該是 ${wanted[side]}`)
      }
      if (focus && document.activeElement !== card.querySelector('.primary')) found.push('焦點不在下一步')
      return found
    },
    [target ?? TARGETS[step], overlaps, focus] as const,
  )
}

/** 一路按到最後，回傳每一步與編號。 */
async function walk(page: Page, options: { fader?: string } = {}) {
  const seen: string[] = []
  for (let guard = 0; guard < 8 && (await card(page).count()) > 0; guard++) {
    const step = (await card(page).getAttribute('data-tour-step'))!
    const count = await card(page).locator('.actions span').textContent()
    seen.push(`${step} ${count}`)
    expect(await problems(page, { target: step === 'fader' || step === 'hide' ? options.fader : undefined }), step).toEqual([])
    await card(page).locator('.primary').click()
    await painted(page)
  }
  return seen
}
/** 沒有切換輸出的地方時，略過那一步。 */
const FIVE = ['fader 1 / 5', 'hide 2 / 5', 'view 3 / 5', 'edit 4 / 5', 'settings 5 / 5']
const SIX = ['fader 1 / 6', 'hide 2 / 6', 'outputs 3 / 6', 'view 4 / 6', 'edit 5 / 6', 'settings 6 / 6']

const change = (page: Page, what: 'plugins' | 'groups' | 'faders', id: string, state: object) =>
  page.evaluate(([what, id, state]) => window.fakeCore.change(what, id, state), [what, id, state] as const)

for (const [width, height] of [[900, 700], [620, 428], [400, 428]] as const) {
  for (const direction of ['vertical', 'horizontal'] as const) {
    for (const style of ['inside', 'knob']) {
      test(`${width}×${height} ${direction} ${style}_每一步都圈住目標，卡片看得到完整內容`, async ({ page }) => {
        await page.setViewportSize({ width, height })
        await page.evaluate(
          ([direction, style]) => {
            window.useView('single', direction)
            window.useStyle(style)
          },
          [direction, style] as const,
        )
        await start(page)
        expect(await walk(page)).toEqual(SIX)
      })
    }
  }
}

for (const [width, height] of [[900, 700], [620, 428], [400, 428]] as const) {
  test(`${width}×${height} 分頁_每一步都圈住目標，卡片看得到完整內容`, async ({ page }) => {
    await page.setViewportSize({ width, height })
    await page.evaluate(() => window.useLayout('tabs'))
    await start(page)
    expect(await walk(page)).toEqual(SIX)
  })
}

test('400×520 換排法那一步_圈住選項與切換的按鈕，卡片不蓋住也不超出', async ({ page }) => {
  await page.setViewportSize({ width: 400, height: 520 })
  await start(page)
  await press(page, '下一步')
  await press(page, '下一步')
  await press(page, '下一步')
  await expect(at(page, 'view')).toBeVisible()
  expect(await problems(page)).toEqual([])
  expect(await problems(page, { target: 'footer [data-tour=view] button' })).toEqual([])
})

for (const language of ['zh-CN', 'ja', 'en'] as const) {
  test(`最小的視窗 ${language}_六步的文字都放得下`, async ({ page }) => {
    await page.setViewportSize({ width: 400, height: 428 })
    await page.evaluate((to) => window.panel.updateSettings({ language: to }), language)
    await start(page)
    expect(await walk(page)).toEqual(SIX)
  })
}

test('外部的樣式_第一步圈住推桿本身的位置', async ({ page }) => {
  await useExternalStyle(page, styleModule(plainStyle()), 'plain')
  await expect(page.locator('[data-channel=f1] .body > div')).toBeVisible()
  await start(page)
  expect(await problems(page)).toEqual([])
})

for (const layout of ['flow', 'grid'] as const) {
  for (const direction of ['vertical', 'horizontal'] as const) {
    test(`總覽 ${layout} ${direction}_回到第一步時圈住總覽裡的推桿`, async ({ page, panel }) => {
      await page.evaluate(() => {
        for (const id of ['win', 'vmic', 'phone']) window.fakeCore.change('groups', id, { hidden: true })
      })
      await start(page)
      await press(page, '下一步')
    await press(page, '下一步')
      await chooseLayout(page, layout)
      await overview(page, direction)
      await expect(page.locator('.card').first()).toBeVisible()
      expect(await problems(page)).toEqual([])
      await press(page, '上一步')
      await press(page, '上一步')
      await expect(at(page, 'fader')).toBeVisible()
      expect(await problems(page, { target: '.card [data-channel=f1]' })).toEqual([])
      await page.locator('[data-channel=f1]').getByRole('slider').press('ArrowDown')
      await expect.poll(() => panel.coreLevel('f1')).toBe(-13)
    })
  }
}

const firstRun = (page: Page, found = false) => page.evaluate((found) => window.fakeCore.firstRun(found), found)
const listWindows = (page: Page) => page.evaluate(() => window.fakeCore.listWindows())

test('第一次開啟_直接進主畫面，列出推桿後教學自動出現一次，看完後不再出現，焦點在設定按鈕', async ({ page }) => {
  await firstRun(page)
  await expect(page.locator('[data-region]')).toBeVisible()
  await painted(page)
  await expect(card(page)).toHaveCount(0)
  await listWindows(page)
  await expect(at(page, 'fader')).toBeVisible()
  expect(await walk(page)).toEqual(SIX)
  await expect(page.locator('[data-tour=settings]')).toBeFocused()
  expect(await seen(page)).toContain('tour')
  await expect(page.locator('[inert]')).toHaveCount(0)
  await expect(page.locator('.toast')).toHaveCount(0)
})

test('偵測到 Matrix_教學結束才跳出提示，加入後推桿直接出現，不送出音量', async ({ page }) => {
  await firstRun(page, true)
  await listWindows(page)
  await expect(card(page)).toBeVisible()
  await expect(page.locator('.toast')).toHaveCount(0)
  const sent = await recordRequests(page)
  await press(page, '略過')
  const toast = page.locator('.toast')
  await expect(toast).toContainText('偵測到 Matrix')
  await expect(page.locator('.list [data-output=dac]')).toHaveCount(0)
  await toast.getByRole('button', { name: '加入 Matrix' }).click()
  await expect(toast).toHaveCount(0)
  await expect(page.locator('.list [data-output=dac]')).toBeVisible()
  expect((await sent.jsonValue()).filter(({ method }) => method.startsWith('fader.'))).toEqual([])
})

test('偵測到 Matrix 但不用_收掉提示，維持只有 Windows', async ({ page }) => {
  await firstRun(page, true)
  await listWindows(page)
  await press(page, '略過')
  await page.locator('.toast').getByRole('button', { name: '不用' }).click()
  await expect(page.locator('.toast')).toHaveCount(0)
  await expect(page.locator('.list [data-output=dac]')).toHaveCount(0)
})

test('插件連不上_教學照樣出現', async ({ page }) => {
  await firstRun(page)
  await page.evaluate(() => window.fakeCore.setPluginState('windows', 'failed'))
  await expect(card(page)).toBeVisible()
})

test('只有總輸出時_沒有隱藏推桿那一步，出現推桿後才有', async ({ page }) => {
  await page.evaluate(() => {
    window.fakeCore.firstRun()
    for (const id of ['w1', 'w2', 'w3', 'w4', 'w5', 'w6', 'w7', 'w8']) window.fakeCore.change('faders', id, { listed: false })
    window.fakeCore.listWindows()
  })

  await expect(at(page, 'fader')).toContainText('1 / 4')
  // 只有總推桿，沒有獨奏
  await expect(card(page).locator('kbd')).toHaveText(['M'])
  // 程式開始發出聲音
  await page.evaluate(() => {
    for (const id of ['w1', 'w2', 'w3']) window.fakeCore.change('faders', id, { listed: true })
  })
  await expect(at(page, 'fader')).toContainText('1 / 6')
  await press(page, '下一步')
  await expect(at(page, 'hide')).toContainText('隱藏推桿')
  expect(await problems(page)).toEqual([])
})

test('隱藏推桿那一步_圈住和第一步相同的推桿，不切換輸出', async ({ page }) => {
  await page.evaluate(() => {
    window.fakeCore.setWindows(true)
    window.panel.selectGroup('phone')
  })
  await start(page)
  const ring = () => page.locator('.ring').boundingBox()
  expect(await problems(page)).toEqual([])
  const first = await ring()
  await press(page, '下一步')
  await expect(at(page, 'hide')).toBeVisible()
  expect(await problems(page)).toEqual([])
  expect(await ring()).toEqual(first)
  expect(await shownOutput(page)).toBe('phone')
})

test('沒有推桿_照空面板的流程', async ({ page }) => {
  for (const id of ['dac', 'win', 'vmic', 'phone']) await emptyOutput(page, id)
  await start(page)
  await expect(card(page).locator('kbd')).toHaveText(['M'])
  for (const [step, count] of [['view', '2 / 4'], ['edit', '3 / 4'], ['settings', '4 / 4']]) {
    await press(page, '下一步')
    await expect(at(page, step)).toContainText(count)
    if (step === 'edit') await expect(card(page)).toContainText('面板還是空的')
  }
})

test('所有輸出都隱藏_從第一個有效的步驟開始', async ({ page }) => {
  await page.evaluate(() => {
    for (const id of ['dac', 'win', 'vmic', 'phone']) window.fakeCore.change('groups', id, { hidden: true })
  })
  await start(page)
  await expect(at(page, 'view')).toContainText('1 / 3')
})

test('關掉獨奏按鈕_第一步不列出 S', async ({ page }) => {
  await start(page)
  await expect(card(page).locator('kbd')).toHaveText(['M', 'S'])
  await page.evaluate(() => window.panel.updateSettings({ soloButton: false }))
  await expect(card(page).locator('kbd')).toHaveText(['M'])
})

test('可以操作的目標直接試用_其他地方點不到，也不會開啟選單', async ({ page, panel }) => {
  await start(page)
  await arranged(page)
  const slider = (await panel.slider('f1').boundingBox())!
  await page.mouse.move(slider.x + slider.width / 2, slider.y + slider.height / 2)
  await page.mouse.wheel(0, 100)
  await expect.poll(() => panel.coreLevel('f1')).toBe(-13)
  await panel.channel('f1').getByRole('button', { name: '靜音' }).click()
  await expect(panel.channel('f1').getByRole('button', { name: '靜音' })).toHaveAttribute('aria-pressed', 'true')
  await panel.channel('f1').locator('.title').first().click()
  await painted(page)
  await expect(page.getByRole('menu')).toHaveCount(0)

  const other = (await panel.slider('f2').boundingBox())!
  await page.mouse.move(other.x + other.width / 2, other.y + other.height / 2)
  await page.mouse.wheel(0, 100)
  await page.mouse.dblclick(other.x + other.width / 2, other.y + other.height / 2)
  await painted(page)
  expect(await panel.coreLevel('f2')).toBe(-6)
  // 編輯版面與設定只說明，不能按
  for (const step of ['hide', 'outputs', 'view', 'edit', 'settings']) {
    await press(page, '下一步')
    await expect(at(page, step)).toBeVisible()
    if (step !== 'edit' && step !== 'settings') continue
    await arranged(page)
    const box = (await page.locator(`[data-tour=${step}]`).boundingBox())!
    await page.mouse.click(box.x + box.width / 2, box.y + box.height / 2)
    await painted(page)
    await expect(at(page, step)).toBeVisible()
  }
})

for (const layout of ['list', 'tabs']) {
  test(`切換輸出的步驟 ${layout}_窄視窗也能直接選，焦點留在按下的輸出，Esc 結束教學`, async ({ page }) => {
    await page.setViewportSize({ width: 620, height: 428 })
    await page.evaluate((to) => window.useLayout(to), layout)
    await start(page)
    await press(page, '下一步')
    await press(page, '下一步')
    const target = layout === 'list' ? page.locator('.list [data-name=win]') : page.locator('[role=tab][data-output=win]')
    await target.click()
    await expect(target).toHaveAttribute(layout === 'list' ? 'aria-pressed' : 'aria-selected', 'true')
    await expect(page.locator('.view [data-channel=f5]')).toBeVisible()
    await expect(at(page, 'outputs')).toBeVisible()
    await expect(target).toBeFocused()
    expect(await problems(page, { focus: false })).toEqual([])
    await page.keyboard.press('Escape')
    await expect(card(page)).toHaveCount(0)
  })
}

test('只用鍵盤_焦點只到卡片與可以操作的目標', async ({ page }) => {
  await start(page)
  for (const target of ['[data-channel=f1]', '[data-tour-none]', '[data-tour=outputs]', '[data-tour-none]']) {
    await arranged(page)
    await expect(card(page).locator('.primary')).toBeFocused()
    const visited: (string | null)[] = []
    for (let presses = 0; presses < 14; presses++) {
      await page.keyboard.press('Tab')
      visited.push(
        await page.evaluate((selector) => {
          const active = document.activeElement!
          if (active === document.body || active.closest('[data-tour-step]') || active.closest(selector)) return null
          // 標題列的圖釘屬於視窗，隨時可以用
          if (active.closest('.window-drag')) return null
          return active.closest('footer [data-tour=view]') && selector === '[data-tour-none]' ? null : active.outerHTML
        }, target),
      )
    }
    expect(visited.filter(Boolean)).toEqual([])
    await press(page, '下一步')
  }
  await page.locator('.primary').press('Enter')
  await expect(at(page, 'settings')).toBeVisible()
})

// 電腦忙碌時，下一次按鍵會比畫面更新先到；停住畫面更新就每次都是這個順序
test('換步驟後畫面還沒更新就再按 Enter_每一次都有作用', async ({ page }) => {
  await start(page)
  await arranged(page)
  await expect(card(page).locator('.primary')).toBeFocused()
  await page.evaluate(async () => {
    const real = window.requestAnimationFrame.bind(window)
    window.requestAnimationFrame = () => 0
    // 已經排定的那一次執行完，之後就不再更新
    for (let frame = 0; frame < 2; frame++) await new Promise(real)
  })
  for (let step = 0; step < 5; step++) {
    await page.keyboard.press('Enter')
    await expect(card(page)).toBeVisible()
    await expect(card(page).locator('.primary')).toBeFocused()
  }
  await expect(at(page, 'settings')).toBeVisible()
})

for (const how of ['略過', 'Escape', '完成']) {
  test(`用「${how}」結束_記成看過，焦點在設定按鈕`, async ({ page }) => {
    await start(page)
    if (how === 'Escape') await page.keyboard.press('Escape')
    if (how === '略過') await press(page, how)
    if (how === '完成') {
      for (let step = 0; step < 5; step++) await press(page, '下一步')
      await press(page, how)
    }
    await expect(card(page)).toHaveCount(0)
    await expect(page.locator('[data-tour=settings]')).toBeFocused()
    expect(await seen(page)).toContain('tour')
    await page.locator('[data-tour=settings]').click()
    await expect(page.getByRole('heading', { name: '一般' })).toBeVisible()
  })
}

test('在關於重看_用目前的排法，沒有切換輸出的地方就略過那一步，不寫入任何設定', async ({ page }) => {
  await overview(page, 'vertical')
  const before = await settings(page)
  const sent = await recordRequests(page)
  await page.locator('[data-tour=settings]').click()
  await page.getByRole('tab', { name: '關於' }).click()
  await page.getByRole('button', { name: '重看' }).click()
  await expect(page.locator('.card').first()).toBeVisible()
  expect(await walk(page, { fader: '.card [data-channel=f1]' })).toEqual(FIVE)
  await expect(page.locator('.card').first()).toBeVisible()
  expect(await settings(page)).toEqual(before)
  const methods = (await sent.jsonValue()).map(({ method }) => method)
  expect(methods.filter((method) => method === 'settings.update' || method.startsWith('group.'))).toEqual([])
})

test('教學期間自己換排法_步驟數跟著變，回上一步略過沒有目標的，結束後維持', async ({ page }) => {
  await start(page)
  await press(page, '下一步')
  await press(page, '下一步')
  await press(page, '下一步')
  await page.locator('footer').getByRole('button', { name: '依序排列' }).click()
  await expect(page.locator('.card').first()).toBeVisible()
  await expect(at(page, 'view')).toContainText('3 / 5')
  await press(page, '上一步')
  await press(page, '上一步')
  await expect(at(page, 'fader')).toContainText('1 / 5')
  expect(await problems(page, { target: '.card [data-channel=f1]' })).toEqual([])
  expect((await settings(page)).layout).toBe('soundfader.layouts/flow')
  await press(page, '略過')
  await expect(page.locator('.card').first()).toBeVisible()
})

test('開始時還看不到視窗_叫出後才量位置，焦點也正確', async ({ page }) => {
  // 縮在系統匣時不會更新畫面
  await page.evaluate(() => {
    const { requestAnimationFrame } = window
    const waiting: FrameRequestCallback[] = []
    window.requestAnimationFrame = (run) => waiting.push(run)
    Object.assign(window, {
      showWindow: () => {
        window.requestAnimationFrame = requestAnimationFrame
        waiting.forEach((run) => requestAnimationFrame(run))
      },
    })
    window.fakeCore.startTour()
  })
  await expect(card(page)).toHaveCSS('visibility', 'hidden')
  await page.setViewportSize({ width: 620, height: 428 })
  await page.evaluate(() => (window as unknown as { showWindow: () => void }).showWindow())
  expect(await problems(page)).toEqual([])
})

/** 只留總輸出。 */
const emptyOutput = (page: Page, id: string) =>
  page.evaluate(async (group) => {
    const { groups, faders } = await window.fakeCore.request('state.get', {})
    for (const one of groups[group].faders) if (!faders[one].master) window.fakeCore.change('faders', one, { listed: false })
  }, id)
const shownOutput = (page: Page) => page.evaluate(() => window.panel.selectedGroup!.id)

test('第一個輸出只有總輸出_先切到有獨奏可以教的輸出，結束後恢復', async ({ page }) => {
  await emptyOutput(page, 'dac')
  const sent = await recordRequests(page)
  await start(page)
  expect(await shownOutput(page)).toBe('win')
  expect(await problems(page, { target: '[data-channel=f5]' })).toEqual([])
  await expect(card(page).locator('kbd')).toHaveText(['M', 'S'])
  await press(page, '略過')
  await expect.poll(() => shownOutput(page)).toBe('dac')
  const updates = (await sent.jsonValue()).filter(({ method }) => /^(settings|group|fader)\.|^page\.seen/.test(method))
  expect(updates).toEqual([{ method: 'page.seen', params: { guide: 'tour' } }])
})

test('目前的輸出已經有獨奏可以教_不切換', async ({ page }) => {
  await page.evaluate(() => window.panel.selectGroup('phone'))
  await start(page)
  expect(await shownOutput(page)).toBe('phone')
})

test('教學已經切換輸出後自己選另一個_以自己選的為準，結束後保留', async ({ page }) => {
  await emptyOutput(page, 'dac')
  await start(page)
  expect(await shownOutput(page)).toBe('win')
  await press(page, '下一步')
  await press(page, '下一步')
  await page.locator('[data-tour=outputs] [data-output=vmic]').click()
  await press(page, '上一步')
  await press(page, '上一步')
  await expect(at(page, 'fader')).toBeVisible()
  expect(await shownOutput(page)).toBe('vmic')
  await press(page, '略過')
  await painted(page)
  expect(await shownOutput(page)).toBe('vmic')
})

test('所有輸出都只有總輸出_留在目前的輸出', async ({ page }) => {
  const outputs = await page.evaluate(() => window.panel.groups.map(({ id }) => id))
  for (const id of outputs) await emptyOutput(page, id)
  await page.evaluate(() => window.panel.selectGroup('phone'))
  await start(page)
  expect(await shownOutput(page)).toBe('phone')
})

test('關掉獨奏按鈕_留在目前的輸出', async ({ page }) => {
  await page.evaluate(() => window.panel.updateSettings({ soloButton: false }))
  await emptyOutput(page, 'dac')
  await start(page)
  expect(await shownOutput(page)).toBe('dac')
  await expect(card(page).locator('kbd')).toHaveText(['M'])
})

test('總輸出排在最前面_第一步仍圈住可以教獨奏的推桿', async ({ page }) => {
  await page.evaluate(() => window.fakeCore.request('fader.order', { group: 'dac', ids: ['dac', 'f1', 'f2', 'f3', 'f4'] }))
  await start(page)
  expect(await problems(page, { target: '[data-channel=f1]' })).toEqual([])
})

test('重看時換成有切換輸出的排法_多出那一步，外框跟著移動', async ({ page }) => {
  await overview(page, 'vertical')
  await start(page)
  await press(page, '下一步')
  await press(page, '下一步')
  await expect(at(page, 'view')).toContainText('3 / 5')
  await page.locator('footer').getByRole('button', { name: '清單' }).click()
  await expect(at(page, 'view')).toContainText('4 / 6')
  // 焦點留在剛按的按鈕
  expect(await problems(page, { focus: false })).toEqual([])
  await press(page, '上一步')
  await expect(at(page, 'outputs')).toBeVisible()
  expect(await problems(page)).toEqual([])
})

test('縮放視窗、增減推桿與離線_外框跟著移動', async ({ page }) => {
  await start(page)
  expect(await problems(page)).toEqual([])
  await page.setViewportSize({ width: 500, height: 500 })
  expect(await problems(page)).toEqual([])
  await page.setViewportSize({ width: 1180, height: 640 })
  await change(page, 'faders', 'f3', { hidden: true })
  await change(page, 'faders', 'f4', { hidden: true })
  expect(await problems(page)).toEqual([])
  await page.evaluate(() => window.fakeCore.setOffline(true))
  expect(await problems(page)).toEqual([])
  // 圈住的推桿消失，改圈下一支
  await change(page, 'faders', 'f1', { hidden: true })
  await expect(at(page, 'fader')).toBeVisible()
  expect(await problems(page, { target: '[data-channel=f2]' })).toEqual([])
})

test('目標永久消失_跳到下一個有效的步驟，步數跟著變', async ({ page }) => {
  await start(page)
  await press(page, '下一步')
  await press(page, '下一步')
  await expect(at(page, 'outputs')).toContainText('3 / 6')
  for (const id of ['win', 'vmic', 'phone']) await change(page, 'groups', id, { hidden: true })
  await expect(at(page, 'view')).toContainText('3 / 5')
  expect(await problems(page)).toEqual([])
  // 又出現時不會跳回去
  await change(page, 'groups', 'win', { hidden: false })
  await expect(at(page, 'view')).toContainText('4 / 6')
})

test('教學期間的訊息_照常累積但不跳出，結束後也不補跳', async ({ page, panel }) => {
  await start(page)
  await page.evaluate(() => window.fakeCore.propose())
  await painted(page)
  await expect(page.locator('.toast')).toHaveCount(0)
  await press(page, '略過')
  await painted(page)
  await expect(page.locator('.toast')).toHaveCount(0)
  await expect(page.locator('footer').getByRole('button', { name: '訊息 (1)' })).toBeVisible()
  expect(Object.values((await panel.core()).messages)).toHaveLength(1)
})

test('標題列與需要決定的對話框_教學期間仍可使用', async ({ page }) => {
  await start(page)
  const close = () => page.locator('header').getByRole('button', { name: '關閉' }).click()
  await close()
  const dialog = page.getByRole('dialog', { name: 'SoundFader 會留在系統匣' })
  await expect(dialog.getByRole('button', { name: '知道了' })).toBeFocused()
  await painted(page)
  await expect(dialog.getByRole('button', { name: '知道了' })).toBeFocused()
  // 只關閉對話框
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await expect(at(page, 'fader')).toBeVisible()
  await close()
  await dialog.getByRole('button', { name: '知道了' }).click()
  expect(await page.evaluate(() => window.left)).toBe('tray')
  await expect(at(page, 'fader')).toBeVisible()
})

test('教學期間_回報正在忙，不會自動重新啟動', async ({ page }) => {
  await start(page)
  await expect.poll(() => page.evaluate(() => window.fakeCore.activity.at(-1))).toBe(true)
  await press(page, '略過')
  await expect.poll(() => page.evaluate(() => window.fakeCore.activity.at(-1))).toBe(false)
})

for (const reducedMotion of ['reduce', 'no-preference'] as const) {
  test(`系統的動態效果是 ${reducedMotion}_${reducedMotion === 'reduce' ? '不淡入' : '淡入'}`, async ({ page }) => {
    await page.emulateMedia({ reducedMotion })
    await start(page)
    const name = await card(page).evaluate((one) => getComputedStyle(one).animationName)
    expect(name === 'none').toBe(reducedMotion === 'reduce')
  })
}
