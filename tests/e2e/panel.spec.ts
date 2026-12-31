import { expect, holdKey, openLayouts, outputButton, recordRequests, test } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

test.describe('推桿', () => {
  test('往上拖曳_音量跟著滑鼠並送到核心', async ({ panel, page }) => {
    const track = await panel.slider('f1').evaluate((slider) => slider.firstElementChild!.clientHeight)
    const move = await panel.grab('f1')
    // -12 dB 在 0.484，往上四分之一個行程是 0.734，換回 -0.7 dB
    await move(0, -track / 4)
    await expect(panel.level('f1')).toHaveValue('-0.7')
    await page.mouse.up()
    expect(await panel.coreLevel('f1')).toBe(-0.7)
  })

  test('橫向往左拖到底_停在負無限大', async ({ panel, page }) => {
    await page.getByRole('button', { name: '橫向', exact: true }).click()
    const move = await panel.grab('f1')
    await move(-2000, 0)
    await page.mouse.up()
    await expect(panel.level('f1')).toHaveValue('-∞')
    expect(await panel.coreLevel('f1')).toBe('-inf')
  })

  test('按住 Shift 拖曳_移動量是五分之一', async ({ panel, page }) => {
    const track = await panel.slider('f3').evaluate((slider) => slider.firstElementChild!.clientHeight)
    const move = await panel.grab('f3')
    await page.keyboard.down('Shift')
    // 0 dB 在 0.75，往上半個行程的五分之一是 0.85，換回 +4.8 dB
    await move(0, -track / 2)
    await expect(panel.level('f3')).toHaveValue('+4.8')
    await page.mouse.up()
  })

  test('拖曳中別處改了音量_以手為準，放開後才同步', async ({ panel, page }) => {
    const move = await panel.grab('f1')
    await move(0, -20)
    const held = await panel.level('f1').inputValue()
    await page.evaluate(() => window.fakeCore.changeElsewhere('f1', -40))
    await expect(panel.level('f1')).toHaveValue(held)
    await page.mouse.up()
    await expect.poll(() => panel.coreLevel('f1').then(String)).toBe(String(Number(held)))
    await page.evaluate(() => window.fakeCore.changeElsewhere('f1', -40))
    await expect(panel.level('f1')).toHaveValue('-40.0')
  })

  for (const [name, remove] of [
    ['收合群組', () => window.fakeCore.request('group.update', { id: 'dac', folded: true })],
    ['換到只顯示別組的排法', () => {
      window.panel.selectGroup('win')
      window.useView('single')
    }],
  ] as const) {
    test(`拖曳中${name}_結束拖曳，之後照常更新`, async ({ panel, page }) => {
      await page.evaluate(() => window.useView('overview'))
      const heldBy = async () => (await panel.core()).faders.f1.heldBy
      const move = await panel.grab('f1')
      await move(0, -20)
      expect(await heldBy()).toBe('window')
      const held = Number(await panel.level('f1').inputValue())
      const slider = (await panel.slider('f1').elementHandle())!
      await page.evaluate(remove as () => void)
      await expect.poll(() => slider.evaluate(({ isConnected }) => isConnected)).toBe(false)
      await expect.poll(heldBy).toBeNull()
      expect(await panel.coreLevel('f1')).toBe(held)
      await page.evaluate(() => window.fakeCore.changeElsewhere('f1', -30))
      await page.evaluate(() => {
        window.useView('overview')
        void window.fakeCore.request('group.update', { id: 'dac', folded: false })
      })
      await expect(panel.level('f1')).toHaveValue('-30.0')
      await page.mouse.up()
    })
  }

  test('按住方向鍵_連續調整', async ({ panel, page }) => {
    await panel.slider('f1').focus()
    await holdKey(page, 'ArrowUp')
    await expect(panel.level('f1')).toHaveValue('-8.0')
  })

  for (const [key, value] of [
    ['ArrowUp', '-11.0'],
    ['ArrowLeft', '-13.0'],
    ['Shift+ArrowUp', '-11.5'],
    ['PageDown', '-15.0'],
    ['Home', '-∞'],
    ['End', '+12.0'],
    ['0', '0.0'],
  ] as const) {
    test(`在推桿按 ${key}_音量變成 ${value}`, async ({ panel }) => {
      await panel.slider('f1').press(key)
      await expect(panel.level('f1')).toHaveValue(value)
    })
  }

  test('在推桿上滾動滾輪_調整音量而不捲動畫面', async ({ panel, page }) => {
    await panel.slider('f1').hover()
    await page.mouse.wheel(0, -100)
    await expect(panel.level('f1')).toHaveValue('-11.0')
    await page.keyboard.down('Shift')
    await page.mouse.wheel(0, 100)
    await expect(panel.level('f1')).toHaveValue('-11.5')
  })

  test('在推桿外滾動滾輪_捲動畫面而不改變音量', async ({ panel, page }) => {
    await page.setViewportSize({ width: 900, height: 520 })
    await page.getByRole('button', { name: '依序排列', exact: true }).click()
    await page.getByRole('heading', { name: 'Topping DAC' }).hover()
    await page.mouse.wheel(0, 100)
    await expect.poll(() => page.locator('.view').evaluate((view) => view.scrollTop)).toBeGreaterThan(0)
    expect(await panel.coreLevel('f1')).toBe(-12)
  })

  test('雙擊推桿_回到 0 dB', async ({ panel }) => {
    await panel.slider('f1').dblclick()
    await expect(panel.level('f1')).toHaveValue('0.0')
  })

  for (const [typed, shown] of [
    ['-7,5 dB', '-7.5'],
    ['99', '+12.0'],
    ['abc', '-12.0'],
  ] as const) {
    test(`輸入音量「${typed}」_顯示 ${shown}`, async ({ panel, page }) => {
      await panel.level('f1').click()
      await page.keyboard.type(typed)
      await page.keyboard.press('Enter')
      await expect(panel.level('f1')).toHaveValue(shown)
    })
  }

  test('輸入到一半按 Esc_還原成目前的音量', async ({ panel, page }) => {
    await panel.level('f1').click()
    await page.keyboard.type('-3')
    await page.keyboard.press('Escape')
    await expect(panel.level('f1')).toHaveValue('-12.0')
    expect(await panel.coreLevel('f1')).toBe(-12)
  })

  test('獨奏一支推桿_其他推桿變淡，總輸出不受影響', async ({ panel }) => {
    await panel.channel('f1').getByRole('button', { name: '獨奏' }).click()
    const faded = (id: string) =>
      panel.slider(id).evaluate((slider) => getComputedStyle(slider.parentElement!).opacity !== '1')
    await expect.poll(() => Promise.all(['f1', 'f2', 'dac'].map(faded))).toEqual([false, true, false])
  })

  test('軟體限制增益_推桿停在 0 dB', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.setLimited(true))
    await panel.slider('f3').press('ArrowUp')
    await panel.slider('f1').press('End')
    await expect(panel.level('f1')).toHaveValue('0.0')
    await expect(panel.level('f3')).toHaveValue('0.0')
  })

  test('插件離線_推桿不能操作，其他插件的推桿照常使用', async ({ panel, page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.fakeCore.setOffline(true)
    })
    await panel.slider('f1').press('End')
    await expect(panel.level('f1')).toHaveValue('-12.0')
    await expect(panel.level('f1')).toBeDisabled()
    await expect(panel.pad('micall')).toBeDisabled()
    await outputButton(page, '喇叭').click()
    await panel.slider('w1').press('ArrowUp')
    await expect(panel.level('w1')).toHaveValue('-5.0')
  })

  test('輸出的裝置停止_清單與推桿變淡並鎖住', async ({ panel, page }) => {
    const row = page.locator('.list [data-output]').first()
    await expect(row).toHaveCSS('opacity', '1')
    await page.evaluate(() => (async () => {
      const { groupOrder } = await window.fakeCore.request('state.get', {})
      window.fakeCore.setStopped(groupOrder[0], true)
    })())
    await expect(row).toHaveCSS('opacity', '0.55')
    await expect(row).toHaveAttribute('title', /裝置離線或已移除/)
    await expect(panel.channel('f1')).toHaveCSS('opacity', '0.45')
    await expect(panel.frame('f1')).toHaveCSS('border-style', 'dashed')
    for (const button of await panel.channel('f1').getByRole('button', { name: /靜音|獨奏/ }).all())
      await expect(button).toBeDisabled()
    await expect(panel.level('f1')).toBeDisabled()
  })

  test('裝置被移除_顯示虛線框並鎖住', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.setUnplugged(true))
    await expect(panel.frame('f1')).toHaveCSS('border-style', 'dashed')
    await expect(panel.level('f1')).toBeDisabled()
  })
})

test.describe('畫面切換', () => {
  test('隱藏過載中的推桿_清單不再標示過載', async ({ page }) => {
    const row = page.locator('.list [data-output=dac]')
    await page.evaluate(() => window.fakeCore.holdLevels({ f2: [3, 3] }))
    await expect(row).toHaveAttribute('data-overload')
    await page.evaluate(() => window.panel.chooseMenuItem('f2', 'hide'))
    await expect(row).not.toHaveAttribute('data-overload')
  })

  test('調整音量_不重新量測版面', async ({ panel, page }) => {
    await page.getByRole('button', { name: '橫向', exact: true }).click()
    await expect(panel.channel('f1')).toHaveAttribute('data-row')
    const measured = page.evaluate(
      () =>
        new Promise<boolean>((resolve) => {
          const view = document.querySelector('.view')!
          // 重新量測時會先拿掉再加回這個樣式
          new MutationObserver(() => resolve(true)).observe(view, { attributes: true })
          addEventListener('layout-checked', () => resolve(false))
        }),
    )
    await panel.slider('f1').press('ArrowUp')
    await expect(panel.level('f1')).toHaveValue('-11.0')
    await page.evaluate(() => dispatchEvent(new Event('layout-checked')))
    expect(await measured).toBe(false)
  })

  test('清單與依序排列_各自記住方向', async ({ panel, page }) => {
    const pressed = (name: string) => page.getByRole('button', { name, exact: true })
    const isRow = () => panel.channel('f1').evaluate((channel) => channel.hasAttribute('data-row'))
    await pressed('橫向').click()
    await pressed('依序排列').click()
    await pressed('直向').click()
    await expect.poll(isRow).toBe(false)
    await pressed('清單').click()
    await expect.poll(isRow).toBe(true)
  })

  test('依序排列時拖動高度_推桿立即改變，勾選自動後配合視窗', async ({ panel, page }) => {
    await page.getByRole('button', { name: '依序排列', exact: true }).click()
    await page.getByRole('button', { name: '直向', exact: true }).click()
    const height = () => panel.slider('f1').evaluate((slider) => (slider as HTMLElement).offsetHeight)
    const automatic = await height()
    await openLayouts(page)
    await page.getByRole('slider', { name: '推桿高度' }).fill('320')
    await expect.poll(height).toBe(320)
    await page.getByRole('checkbox', { name: '配合視窗自動調整' }).check()
    await expect.poll(height).toBe(automatic)
  })
})

test.describe('右鍵選單', () => {
  test('用鍵盤從名稱開啟_選擇後執行，並把焦點還給名稱', async ({ panel, page }) => {
    const title = panel.channel('f2').getByRole('button', { name: 'System', exact: true })
    await title.focus()
    await page.keyboard.press('Enter')
    await expect(page.getByRole('menuitemcheckbox', { name: '靜音' })).toBeFocused()
    await page.keyboard.press('Enter')
    await expect(panel.channel('f2').getByRole('button', { name: '靜音' })).toHaveAttribute('aria-pressed', 'true')
    await expect(title).toBeFocused()
  })

  test('在推桿按右鍵後按 Esc_關閉選單', async ({ panel, page }) => {
    await panel.slider('f1').click({ button: 'right' })
    await expect(page.getByRole('menu', { name: '麥克風' })).toBeVisible()
    await page.keyboard.press('ArrowDown')
    await expect(page.getByRole('menuitemcheckbox', { name: '獨奏' })).toBeFocused()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('menu')).toHaveCount(0)
  })

  test('選單開著時音量改變_焦點留在原本的項目', async ({ panel, page }) => {
    await panel.channel('f1').getByRole('button', { name: '麥克風', exact: true }).click()
    await page.keyboard.press('ArrowDown')
    await page.evaluate(() => window.fakeCore.changeElsewhere('f1', -20))
    await expect(panel.level('f1')).toHaveValue('-20.0')
    await expect(page.getByRole('menuitemcheckbox', { name: '獨奏' })).toBeFocused()
  })

  test('選單開著時收合按鈕區_選單一起關閉', async ({ panel, page }) => {
    await panel.pad('listen').click()
    await page.getByRole('button', { name: '按鈕', expanded: true }).click()
    await expect(page.getByRole('menu')).toHaveCount(0)
  })

  test('選單開著時在沒有自訂選單的地方按右鍵_關閉選單', async ({ panel, page }) => {
    await panel.slider('f1').click({ button: 'right' })
    await expect(page.getByRole('menu')).toBeVisible()
    await page.locator('header').click({ button: 'right', position: { x: 200, y: 10 } })
    await expect(page.getByRole('menu')).toHaveCount(0)
  })

  test('點選單以外的地方_關閉選單', async ({ panel, page }) => {
    await panel.channel('f1').getByRole('button', { name: '麥克風', exact: true }).click()
    await expect(page.getByRole('menu')).toBeVisible()
    await page.getByRole('button', { name: '清單', exact: true }).click()
    await expect(page.getByRole('menu')).toHaveCount(0)
  })

  test('插件離線_選單只能隱藏與編輯', async ({ panel, page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.fakeCore.setPluginState('windows', 'offline')
    })
    await outputButton(page, '喇叭').click()
    await panel.channel('w1').getByRole('button', { name: 'Chrome', exact: true }).click()
    for (const name of ['靜音', '獨奏']) await expect(page.getByRole('menuitemcheckbox', { name })).toBeDisabled()
    await expect(page.getByRole('menuitem', { name: '輸出到' })).toBeDisabled()
    await expect(page.getByRole('menuitem', { name: '輸出到' })).toContainText('Windows 離線')
    await expect(page.getByRole('menuitemcheckbox', { name: '隱藏' })).toBeFocused()
    await expect(page.getByRole('menuitem', { name: '編輯…' })).toBeEnabled()
  })

  test('在清單按右鍵_可以隱藏群組', async ({ page }) => {
    await outputButton(page, '螢幕').click({ button: 'right' })
    await page.getByRole('menuitemcheckbox', { name: '隱藏輸出' }).click()
    await expect(outputButton(page, '螢幕')).toHaveCount(0)
  })

  test('隱藏全部群組_顯示說明', async ({ page }) => {
    for (const name of ['Topping DAC', '螢幕', '虛擬麥克風', '手機']) {
      await outputButton(page, name).click({ button: 'right' })
      await page.getByRole('menuitemcheckbox', { name: '隱藏輸出' }).click()
      await expect(outputButton(page, name)).toHaveCount(0)
    }
    await expect(page.getByText('所有輸出都已隱藏')).toBeVisible()
  })

  test('選擇插件提供的選項_推桿移到另一個群組', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.setWindows(true))
    await outputButton(page, '喇叭').click()
    await panel.channel('w1').getByRole('button', { name: 'Chrome', exact: true }).click()
    await page.getByRole('menuitem', { name: '輸出到' }).click()
    await page.getByRole('menuitemradio', { name: '耳機' }).click()
    await outputButton(page, '耳機').click()
    // 每個輸出是不同的推桿
    await expect(panel.channel('w1@ws2')).toBeVisible()
  })
})

test.describe('按鈕', () => {
  test('切換按鈕_啟用後靜音，再按一次恢復', async ({ panel }) => {
    const mute = panel.channel('f1').getByRole('button', { name: '靜音' })
    await panel.pad('micall').click()
    await expect(panel.pad('micall')).toHaveAttribute('aria-pressed', 'true')
    await expect(mute).toHaveAttribute('aria-pressed', 'true')
    await panel.pad('micall').click()
    await expect(mute).toHaveAttribute('aria-pressed', 'false')
  })

  test('按住按鈕_放開後恢復，滑出按鈕再放開也一樣', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.addTalkPad())
    await outputButton(page, '虛擬麥克風').click()
    const mute = panel.channel('f9').getByRole('button', { name: '靜音' })
    await mute.click()
    await panel.pad('talk').hover()
    await page.mouse.down()
    await expect(mute).toHaveAttribute('aria-pressed', 'false')
    await page.mouse.move(5, 5)
    await page.mouse.up()
    await expect(mute).toHaveAttribute('aria-pressed', 'true')
  })

  test('用空白鍵按住按鈕_放開後恢復', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.addTalkPad())
    await outputButton(page, '虛擬麥克風').click()
    const mute = panel.channel('f9').getByRole('button', { name: '靜音' })
    await mute.click()
    await panel.pad('talk').focus()
    await page.keyboard.down('Space')
    await expect(mute).toHaveAttribute('aria-pressed', 'false')
    await page.keyboard.up('Space')
    await expect(mute).toHaveAttribute('aria-pressed', 'true')
  })

  test('空白鍵按著不放_維持按住，放開後才恢復', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.addTalkPad())
    const sent = await recordRequests(page)
    await panel.pad('talk').focus()
    await holdKey(page, 'Space')
    await expect(panel.pad('talk')).toHaveAttribute('aria-pressed', 'true')
    await page.keyboard.up('Space')
    await expect(panel.pad('talk')).toHaveAttribute('aria-pressed', 'false')
    const methods = (await sent.jsonValue()).map(({ method }) => method)
    expect(methods.filter((method) => method.startsWith('pad.'))).toEqual(['pad.press', 'pad.release'])
  })

  test('需要確認的按鈕_3 秒內沒有再按就取消', async ({ panel, page }) => {
    await page.clock.install()
    await panel.pad('restart').click()
    await expect(panel.pad('restart')).toHaveText('再按一次確認')
    await page.clock.runFor(3000)
    await expect(panel.pad('restart')).toHaveText('重啟 Matrix 音訊')
    await expect(page.getByRole('img', { name: 'Matrix 已連線' })).toBeVisible()
  })

  test('需要確認的按鈕_再按一次才執行', async ({ panel, page }) => {
    await panel.pad('restart').click()
    await panel.pad('restart').click()
    await expect(page.getByRole('img', { name: 'Matrix 重新連線中…' })).toBeVisible()
  })

  test('需要確認的按鈕按住 Enter_不算再按一次', async ({ panel, page }) => {
    await panel.pad('restart').focus()
    await holdKey(page, 'Enter')
    await expect(panel.pad('restart')).toHaveText('再按一次確認')
    expect((await panel.core()).plugins.matrix.state).toBe('connected')
  })

  for (const key of ['Enter', 'Space']) {
    test(`按住 ${key}_靜音只切換一次`, async ({ panel, page }) => {
      const mute = panel.channel('f1').getByRole('button', { name: '靜音' })
      const sent = await recordRequests(page)
      await mute.focus()
      await holdKey(page, key)
      await page.keyboard.up(key)
      await expect(mute).toHaveAttribute('aria-pressed', 'true')
      expect((await sent.jsonValue()).filter(({ method }) => method === 'fader.mute')).toHaveLength(1)
    })
  }

  test('在名稱上按住 Enter_只開啟選單，不執行裡面的項目', async ({ panel, page }) => {
    await panel.channel('f1').locator('[data-title]').focus()
    await holdKey(page, 'Enter')
    await expect(page.getByRole('menuitemcheckbox', { name: '靜音' })).toBeFocused()
    expect((await panel.core()).faders.f1.mute).toBe(false)
  })

  test('多選項按鈕_用鍵盤選擇後顯示目前的選項', async ({ panel, page }) => {
    await panel.pad('listen').focus()
    await page.keyboard.press('Enter')
    await expect(page.getByRole('menuitemradio', { name: '日常' })).toBeFocused()
    await page.keyboard.press('ArrowUp')
    await page.keyboard.press('Enter')
    await expect(panel.pad('listen')).toContainText('夜間')
    await expect(panel.level('dac')).toHaveValue('-20.0')
    await panel.slider('dac').press('ArrowUp')
    await expect(panel.pad('listen')).toContainText('自訂')
  })

  test('收合按鈕區_有靜音按鈕啟用時顯示紅點', async ({ panel, page }) => {
    await panel.pad('micall').click()
    const header = page.getByRole('button', { name: '按鈕', expanded: true })
    await header.click()
    await expect(panel.pad('micall')).toHaveCount(0)
    await expect(page.getByRole('button', { expanded: false, name: '按鈕' }).getByTitle('靜音')).toBeVisible()
  })
})

test.describe('訊息', () => {
  test('按鈕動作失敗_跳出訊息並可重試', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.fail(true))
    const toast = page.getByRole('status').filter({ hasText: '沒有全部完成' })
    await expect(toast).toContainText('麥克風 → 虛擬麥克風')
    await toast.getByRole('button', { name: '重試失敗的項目' }).click()
    await expect(toast).toHaveCount(0)
  })

  test('跳出的訊息_12 秒後收進鈴鐺，指著時不倒數', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.fail(true))
    const toast = page.getByRole('status')
    // 倒數條是瀏覽器動畫，直接快轉而不等待
    const forward = (ms: number) =>
      toast.evaluate((element, step) => {
        const bar = element
          .getAnimations({ subtree: true })
          .find(({ playState, effect }) => playState === 'running' && effect?.getTiming().duration === 12_000)
        if (bar) bar.currentTime = Number(bar.currentTime) + step
      }, ms)
    await toast.hover()
    await forward(20_000)
    await expect(toast).toBeVisible()
    await page.mouse.move(5, 5)
    await forward(11_000)
    await expect(toast).toBeVisible()
    await forward(1000)
    await expect(toast).toHaveCount(0)
    await expect(page.getByRole('button', { name: '訊息 (1)' })).toBeVisible()
  })

  for (const [name, post] of [
    ['AI 的提案', async () => window.fakeCore.propose()],
    ['AI 套用的修改', async () => {
      window.fakeCore.propose()
      await window.panel.pressMessageButton(window.panel.toast!.id, 'accept')
    }],
    ['按鈕失敗的說明', async () => window.fakeCore.fail(true)],
  ] as const) {
    test(`跳出${name}時按 ✕_只收起並留在鈴鐺裡，按鈕都還能用；在訊息視窗按 ✕ 才刪除`, async ({ page }) => {
      await page.evaluate(post)
      const toast = page.locator('.toast')
      const buttons = await toast.locator('.buttons').getByRole('button').allTextContents()
      await toast.getByRole('button', { name: '關閉' }).click()
      await expect(toast).toHaveCount(0)
      await page.getByRole('button', { name: /^訊息/ }).click()
      const center = page.getByRole('dialog', { name: '訊息' })
      await expect(center).toBeVisible()
      expect(buttons.length).toBeGreaterThan(0)
      for (const button of buttons) await expect(center.getByRole('button', { name: button })).toBeVisible()
      await center.getByRole('button', { name: '關閉' }).click()
      await expect(page.getByText('目前沒有訊息')).toBeVisible()
    })
  }

  test('訊息的文字都從標題對齊_長的項目換行後不疊在一起，出現捲軸時內容不移動', async ({ page }) => {
    const post = (kind: string) =>
      page.evaluate((to) => {
        const names = ['Voicemeeter Virtual Input → Topping USB Audio Device', 'Microphone (Yamaha Steinberg USB) → XV272U (NVIDIA High Definition Audio)', 'System → Phone']
        const items = names.map((title) => ({ title, body: [], target: { type: 'fader' as const, id: 'f1' } }))
        window.fakeCore.addMessage({ kind: to, level: 'info', title: 'Found faders', body: 'They are hidden for now', items, buttons: [{ id: 'keep', label: 'Keep', primary: false }] })
      }, kind)
    await post('first')
    await page.getByRole('button', { name: '訊息 (1)' }).click()
    const card = page.getByRole('dialog', { name: '訊息' }).locator('article').last()
    /** 文字實際畫在哪裡。 */
    const measure = () =>
      card.evaluate((element) => {
        const text = (one: Element) => {
          const range = document.createRange()
          range.selectNodeContents(one)
          return range.getBoundingClientRect()
        }
        const all = (selector: string) => [...element.querySelectorAll(selector)].map(text)
        const lefts = [...all('header b'), ...all('.body'), element.querySelector('.buttons')!.getBoundingClientRect()].map(({ left }) => Math.round(left))
        return { lefts, items: all('li').map(({ top, bottom }) => ({ top, bottom })), right: text(element.querySelector('time')!).right }
      })
    const alone = await measure()
    expect(new Set(alone.lefts).size).toBe(1)
    alone.items.slice(1).forEach(({ top }, index) => expect(top).toBeGreaterThanOrEqual(alone.items[index].bottom))
    for (const kind of ['second', 'third', 'fourth', 'fifth']) await post(kind)
    const list = page.getByRole('dialog', { name: '訊息' }).locator('.list')
    await expect.poll(() => list.evaluate((element) => element.scrollHeight > element.clientHeight)).toBe(true)
    const scrolled = await measure()
    expect(scrolled.lefts).toEqual(alone.lefts)
    expect(scrolled.right).toBe(alone.right)
  })

  test('開啟訊息視窗_清掉未讀數，關閉時焦點回到鈴鐺', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.setOffline(true))
    await page.getByRole('button', { name: '訊息 (1)' }).click()
    await expect(page.getByRole('dialog', { name: '訊息' })).toContainText('找不到 Matrix')
    await page.getByRole('button', { name: '全部清除' }).focus()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('dialog')).toHaveCount(0)
    await expect(page.getByRole('button', { name: '訊息', exact: true })).toBeFocused()
  })

  test('同意 AI 的提案後點項目_切換到新推桿並可復原', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.propose())
    await page.getByRole('button', { name: '同意並套用' }).click()
    await expect(panel.pad('meeting')).toBeVisible()
    await page.getByRole('button', { name: '新增推桿「Chat → 虛擬麥克風」' }).click()
    await expect(panel.channel('ai')).toBeInViewport()
    await page.getByRole('button', { name: '訊息 (1)' }).click()
    await page.getByRole('button', { name: '復原' }).click()
    await expect(panel.channel('ai')).toHaveCount(0)
    await expect(panel.pad('meeting')).toHaveCount(0)
  })

  test('訊息的按鈕有風險_再按一次才執行，逾時取消', async ({ page }) => {
    await page.clock.install()
    await page.evaluate(() => window.fakeCore.setLimited(true))
    await page.getByRole('button', { name: '訊息 (1)' }).click()
    const message = page.getByRole('article')
    await message.getByRole('button', { name: '解除限制' }).click()
    await expect(message.getByRole('button', { name: '再按一次確認' })).toBeVisible()
    await page.clock.runFor(3000)
    await message.getByRole('button', { name: '解除限制' }).click()
    await message.getByRole('button', { name: '再按一次確認' }).click()
    await expect(message).toHaveCount(0)
  })

  test('軟體限制增益_燈號取得焦點時顯示原因', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.setLimited(true))
    await page.getByRole('img', { name: 'Matrix 限制了遠端增益' }).focus()
    await expect(page.getByRole('tooltip')).toContainText('Limit Remote Gain to 0dBfs')
    await expect(page.getByRole('tooltip')).toBeVisible()
  })
})

test('按 Ctrl+R_重新載入畫面；單獨按 R 不會', async ({ panel, page }) => {
  await page.evaluate(() => (document.title = '重新載入前'))
  await panel.slider('f1').focus()
  await page.keyboard.press('r')
  await expect(page).toHaveTitle('重新載入前')
  await page.keyboard.press('Control+r')
  await expect(page).not.toHaveTitle('重新載入前')
  await expect(panel.channel('f1')).toBeVisible()
})
