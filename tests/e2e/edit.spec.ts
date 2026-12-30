import type { Page } from '@playwright/test'
import { expect, outputButton, test } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

test.describe('編輯模式', () => {
  test('按 Esc_一次只關最上面一層：選單、側欄，最後才離開編輯', async ({ panel, page }) => {
    await panel.startEditing()
    await panel.editChannel('f2')
    await panel.channel('f1').click({ button: 'right', position: { x: 5, y: 30 } })
    await expect(page.getByRole('menu')).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('menu')).toHaveCount(0)
    await expect(panel.inspector()).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(panel.inspector()).toHaveCount(0)
    await expect(page.getByRole('button', { name: '完成' })).toBeVisible()
    await page.keyboard.press('Escape')
    await expect(page.getByRole('button', { name: '編輯版面', exact: true })).toBeVisible()
  })

  test('在側欄的名稱欄按 Esc_只關側欄，改過的名稱可以復原', async ({ panel, page }) => {
    await panel.startEditing()
    await panel.editChannel('f2')
    await panel.inspector().getByRole('textbox', { name: '名稱與顏色' }).fill('打錯')
    await page.keyboard.press('Escape')
    await expect(panel.inspector()).toHaveCount(0)
    await page.keyboard.press('Control+z')
    await expect(panel.channel('f2').locator('[data-title-text]')).toHaveText('System')
  })

  test('按完成_離開編輯並關閉側欄', async ({ panel, page }) => {
    await panel.startEditing()
    await panel.editChannel('f2')
    await page.getByRole('button', { name: '完成' }).click()
    await expect(page.getByRole('button', { name: '編輯版面', exact: true })).toBeVisible()
    await expect(panel.inspector()).toHaveCount(0)
  })

  test('編輯中開啟設定再回來_仍在編輯、側欄與復原紀錄都還在；設定頁開著時不能復原', async ({ panel, page }) => {
    await panel.startEditing()
    await panel.editChannel('f2')
    await panel.inspector().getByRole('button', { name: '鎖定位置' }).click()
    const slot = async () => (await panel.core()).faders.f2.slot
    expect(await slot()).toBe(1)
    await page.getByRole('button', { name: '設定', exact: true }).click()
    await expect(page.getByRole('heading', { name: '一般' })).toBeVisible()
    // 編輯版面的工具在設定頁沒有作用
    await expect(page.getByRole('button', { name: /完成|新增推桿|復原上一步/ })).toHaveCount(0)
    await page.keyboard.press('Control+z')
    expect(await slot()).toBe(1)
    await page.keyboard.press('Escape')
    await expect(page.getByRole('button', { name: '完成' })).toBeVisible()
    await expect(panel.inspector().getByRole('textbox', { name: '名稱與顏色' })).toHaveValue('System')
    await page.keyboard.press('Control+z')
    await expect.poll(slot).toBeNull()

    await page.getByRole('button', { name: '設定', exact: true }).click()
    await panel.startEditing()
    await expect(page.getByRole('button', { name: '完成' })).toBeVisible()
    await expect(panel.channel('f1')).toBeVisible()
  })

  test('滑鼠停在名稱與按鈕上_說明可以做什麼，離開編輯後只剩名稱', async ({ panel, page }) => {
    const title = panel.channel('f2').locator('[data-title]')
    await expect(title).toHaveAttribute('title', 'System')
    await panel.startEditing()
    await expect(title).toHaveAttribute('title', 'System · 點一下開啟設定')
    await expect(panel.pad('micall')).toHaveAttribute('title', /^麥克風全部靜音\n拖曳按鈕可移到任一格，拖曳右下角可調整大小/)
    await page.getByRole('button', { name: '完成' }).click()
    await expect(title).toHaveAttribute('title', 'System')
    await expect(panel.pad('micall')).toHaveAttribute('title', '麥克風全部靜音')
  })

  test('再點一次已經選取的推桿_關閉側欄', async ({ panel }) => {
    await panel.startEditing()
    await panel.editChannel('f2')
    await expect(panel.inspector()).toBeVisible()
    await panel.editChannel('f2')
    await expect(panel.inspector()).toHaveCount(0)
  })

  for (const [width, height] of [
    [900, 700],
    [560, 640],
    [400, 520],
    [400, 428],
  ] as const) {
    for (const view of ['single', 'overview'] as const) {
      for (const direction of ['vertical', 'horizontal'] as const) {
        test(`${width} × ${height} ${view} ${direction}_右鍵編輯後看得到推桿，側欄沒有蓋住`, async ({ panel, page }) => {
          await page.setViewportSize({ width, height })
          await page.evaluate(
            ([v, d]) => {
              window.useView(v, d)
              window.panel.selectGroup('phone')
            },
            [view, direction] as const,
          )
          await panel.channel('f13').locator('.title').last().click()
          await page.getByRole('menuitem', { name: '編輯…' }).click()
          await expect(panel.inspector().getByRole('heading', { name: '手機' })).toBeVisible()
          await expect
            .poll(() =>
              panel.channel('f13').evaluate((channel) => {
                const { left, top, width: w } = channel.getBoundingClientRect()
                // 名稱所在的位置，最上層要是推桿自己
                const y = channel.querySelector('[data-title-icon]')!.parentElement!.getBoundingClientRect()
                const hit = document.elementFromPoint(left + Math.min(w / 2, 60), y.top + y.height / 2)
                return top >= 0 && channel.contains(hit)
              }),
            )
            .toBe(true)
        })
      }
    }
  }

  test('從清單編輯群組_切到那個輸出', async ({ panel, page }) => {
    await outputButton(page, '手機').click({ button: 'right' })
    await page.getByRole('menuitem', { name: '編輯…' }).click()
    await expect(outputButton(page, '手機')).toHaveAttribute('aria-pressed', 'true')
    await expect(panel.inspector().getByRole('textbox', { name: '輸出名稱', exact: true })).toHaveValue('手機')
  })
})

test.describe('推桿與總推桿', () => {
  test.beforeEach(({ panel }) => panel.startEditing())

  test('輸入名稱_推桿立即改名，清空後恢復原本的名稱', async ({ panel }) => {
    await panel.editChannel('f2')
    const name = panel.inspector().getByRole('textbox', { name: '名稱與顏色' })
    await name.fill('遊戲 ')
    await expect(panel.channel('f2').locator('[data-title-text]')).toHaveText('遊戲')
    // 輸入到一半，核心去掉空白後的名稱不能蓋掉
    await expect(name).toHaveValue('遊戲 ')
    await name.fill('')
    await name.blur()
    await expect(name).toHaveValue('System')
    expect((await panel.core()).faders.f2.name).toBeNull()
  })

  test('改名稱_同一個來源在每個輸出一起改；只改這一支時其他不變，關掉就回到跟著來源', async ({ panel }) => {
    // f2 是 DAC 的 System，f6 是螢幕的
    const names = async () => {
      const { f2, f6 } = (await panel.core()).faders
      return [f2.name, f6.name]
    }
    await panel.editChannel('f2')
    const name = panel.inspector().getByRole('textbox', { name: '名稱與顏色' })
    const only = panel.inspector().getByRole('checkbox', { name: '只改這一支' })
    await name.fill('系統')
    await expect.poll(names).toEqual(['系統', '系統'])
    await only.check()
    await name.fill('遊戲')
    await expect.poll(names).toEqual(['遊戲', '系統'])
    await only.uncheck()
    await expect.poll(names).toEqual(['系統', '系統'])
    await expect(only).not.toBeChecked()
  })

  test('來源只有一支推桿或是總推桿_沒有「只改這一支」', async ({ panel, page }) => {
    const only = panel.inspector().getByRole('checkbox', { name: '只改這一支' })
    await panel.editChannel('dac')
    await expect(panel.inspector().getByRole('textbox', { name: '總輸出名稱與顏色' })).toBeVisible()
    await expect(only).toHaveCount(0)
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.panel.selectGroup('ws')
    })
    await panel.editChannel('w1')
    await expect(panel.inspector().getByRole('textbox', { name: '名稱與顏色' })).toBeVisible()
    await expect(only).toHaveCount(0)
  })

  test('更改總輸出與輸出的名稱_各自顯示', async ({ panel, page }) => {
    await panel.editChannel('dac')
    await panel.inspector().getByRole('textbox', { name: '總輸出名稱與顏色' }).fill('總音量')
    await panel.inspector().getByRole('textbox', { name: '輸出名稱', exact: true }).fill('耳擴')
    await expect(panel.channel('dac').locator('[data-title-text]')).toHaveText('總音量')
    await expect(outputButton(page, '耳擴')).toBeVisible()
  })

  test('更改顏色、圖示與標題顯示_推桿跟著改變', async ({ panel }) => {
    await panel.editChannel('f2')
    await panel.inspector().getByLabel('顏色', { exact: true }).fill('#ff0000')
    await expect(panel.channel('f2')).toHaveCSS('--channel', '#ff0000')
    await panel.inspector().getByRole('button', { name: '圖示', exact: true }).click()
    await expect(panel.channel('f2').locator('[data-title-text]')).toHaveCount(0)
    await panel.inspector().getByRole('button', { name: 'star' }).click()
    expect((await panel.core()).faders.f2.icon).toEqual({ builtin: 'star' })
  })

  test('程式改用內建圖示後_可以換回原本的圖示', async ({ panel, page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.panel.selectGroup('ws')
    })
    await panel.editChannel('w1')
    const original = panel.inspector().getByRole('button', { name: '原本的圖示' })
    await expect(original).toHaveAttribute('aria-pressed', 'true')
    await panel.inspector().getByRole('button', { name: 'star' }).click()
    await expect(panel.channel('w1').locator('img')).toHaveCount(0)
    await original.click()
    await expect(panel.channel('w1').locator('img')).toBeVisible()
  })

  test('鎖定位置_顯示第幾格', async ({ panel }) => {
    await panel.editChannel('f2')
    await panel.inspector().getByRole('button', { name: '鎖定位置' }).click()
    await expect(panel.inspector().getByText('固定在第 2 格')).toBeVisible()
    await expect(panel.channel('f2').getByRole('button', { name: /已鎖定/ })).toBeVisible()
  })

  test('隱藏推桿_淡色排在最後，可以重新顯示，離開後不列出', async ({ panel, page }) => {
    await panel.editChannel('f1')
    await panel.inspector().getByRole('checkbox', { name: '在主畫面顯示' }).uncheck()
    const last = page.locator('[data-channel]').last()
    await expect(last).toHaveAttribute('data-channel', 'f1')
    await expect(last.locator('.body > *')).toHaveCSS('border-style', 'dashed')
    await page.getByRole('button', { name: '完成' }).click()
    await expect(panel.channel('f1')).toHaveCount(0)
    await panel.startEditing()
    await panel.channel('f1').getByRole('button', { name: '麥克風: 重新顯示' }).click()
    await expect(page.locator('[data-channel]').first()).toHaveAttribute('data-channel', 'f1')
  })

  for (const view of ['single', 'overview'] as const) {
    test(`${view} 隱藏群組_排在最後並可重新顯示`, async ({ panel, page }) => {
      await page.evaluate((v) => window.useView(v), view)
      await panel.editChannel('dac')
      await panel.inspector().getByRole('checkbox', { name: '在主畫面顯示這個輸出' }).uncheck()
      await expect(page.getByText('這個輸出已隱藏')).toBeVisible()
      expect((await panel.core()).groupOrder.at(-1)).toBe('dac')
      await page.getByRole('main').getByRole('button', { name: '重新顯示' }).click()
      await expect(page.getByText('這個輸出已隱藏')).toHaveCount(0)
      expect((await panel.core()).groupOrder[0]).toBe('dac')
    })
  }

  test('新增還沒接通的來源_提示會先靜音，加入後選取它', async ({ panel, page }) => {
    await page.getByRole('button', { name: '新增推桿' }).click()
    const inspector = panel.inspector()
    // 目前的輸出已經有這四個來源
    await expect(inspector.getByRole('button', { name: '麥克風 已有推桿' })).toBeDisabled()
    await inspector.getByRole('button', { name: '手機' }).click()
    await inspector.getByRole('button', { name: '麥克風', exact: true }).click()
    await expect(inspector).toContainText('調整「麥克風」送到「手機」的音量')
    await expect(inspector).toContainText('還沒接通這條路由')
    await inspector.getByRole('textbox', { name: '3. 名稱' }).fill('通話')
    await inspector.getByRole('button', { name: '加入' }).click()

    const added = Object.values((await panel.core()).faders).find(({ name }) => name === '通話')!
    expect(added).toMatchObject({
      group: 'phone',
      mute: true,
      source: 'mic',
    })
    await expect(panel.channel(added.id)).toBeInViewport()
    await expect(inspector.getByRole('textbox', { name: '名稱與顏色' })).toHaveValue('通話')
  })

  test('新增推桿時來源的裝置不在_不能選並說明原因', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.loseSource('mic'))
    await page.getByRole('button', { name: '新增推桿' }).click()
    const inspector = panel.inspector()
    await inspector.getByRole('button', { name: '手機' }).click()
    await expect(inspector.getByRole('button', { name: '麥克風 裝置不在' })).toBeDisabled()
  })

  test('新增推桿時來源的推桿隱藏了_不能選並說明原因', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.request('fader.update', { id: 'f1', hidden: true }))
    await page.getByRole('button', { name: '新增推桿' }).click()
    await expect(panel.inspector().getByRole('button', { name: '麥克風 已有隱藏的推桿' })).toBeDisabled()
  })

  test('新增推桿_先選輸出再選來源，換輸出才清掉已選的來源', async ({ panel, page }) => {
    await page.getByRole('button', { name: '新增推桿' }).click()
    const inspector = panel.inspector()
    await expect(inspector.getByRole('heading', { level: 3 })).toHaveText([/^1\. 要調整哪個輸出/, /^2\. 要控制哪個聲音/, /^3\. 名稱/])
    await inspector.getByRole('button', { name: '虛擬麥克風' }).click()
    await inspector.getByRole('button', { name: 'Chat' }).click()
    await expect(inspector.getByRole('button', { name: '加入' })).toBeEnabled()
    await inspector.getByRole('button', { name: '手機' }).click()
    await expect(inspector.getByRole('button', { name: '加入' })).toBeDisabled()
  })

  test('變更來源_按套用才改變', async ({ panel, page }) => {
    await outputButton(page, '虛擬麥克風').click()
    await panel.editChannel('f10')
    const inspector = panel.inspector()
    await inspector.getByRole('button', { name: '變更來源' }).click()
    await inspector.getByRole('button', { name: 'System' }).click()
    await inspector.getByRole('button', { name: 'Browser' }).click()
    const sources = async () => (await panel.core()).faders.f10.source
    expect(await sources()).toBe('sys')
    await inspector.getByRole('button', { name: '套用' }).click()
    await expect.poll(sources).toBe('web')
    await expect(panel.channel('f10').locator('[data-title-text]')).toHaveText('Browser')
  })

  test('變更來源會換掉原本的_套用前提醒原本的來源仍會出聲', async ({ panel, page }) => {
    await outputButton(page, '虛擬麥克風').click()
    await panel.editChannel('f10')
    const inspector = panel.inspector()
    const warning = inspector.getByText('原本的來源仍會出聲')
    const before = (await panel.core()).faders
    await inspector.getByRole('button', { name: '變更來源' }).click()
    await expect(warning).toHaveCount(0)
    // 一支推桿只有一個來源，選別的就換掉
    await inspector.getByRole('button', { name: 'Browser' }).click()
    await expect(inspector.getByRole('button', { name: 'System' })).toHaveAttribute('aria-pressed', 'false')
    await expect(inspector).toContainText('調整「Browser」送到')
    await expect(warning).toBeVisible()
    // 只是提醒，沒有改變任何推桿
    expect((await panel.core()).faders).toEqual(before)
    await inspector.getByRole('button', { name: '取消', exact: true }).click()
    await expect(warning).toHaveCount(0)
  })

  test('路由在軟體裡中斷_標示未接通，重新接通後先靜音', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.unlink('f2'))
    await expect(panel.channel('f2')).toContainText('未接通')
    await panel.editChannel('f2')
    await panel.inspector().getByRole('button', { name: '重新接通' }).click()
    await expect(panel.inspector().getByRole('button', { name: '重新接通' })).toHaveCount(0)
    expect((await panel.core()).faders.f2).toMatchObject({ source: 'sys', mute: true, availability: 'active' })
  })

  test('刪除沒有接通的推桿後復原_回到原位', async ({ panel, page }) => {
    await panel.editChannel('f2')
    const remove = panel.inspector().getByRole('button', { name: '刪除' })
    await expect(remove).toHaveCount(0)
    await page.evaluate(() => window.fakeCore.unlink('f2'))
    await remove.click()
    await expect(panel.channel('f2')).toHaveCount(0)
    await panel.inspector().getByRole('button', { name: '復原' }).click()
    await expect(page.locator('[data-channel]').nth(1)).toHaveAttribute('data-channel', 'f2')
  })

  test('插件自動列出的推桿_不能刪除也不能變更來源', async ({ panel, page }) => {
    await page.evaluate(() => {
      window.fakeCore.setWindows(true)
      window.panel.selectGroup('ws')
    })
    await panel.editChannel('w1')
    await expect(panel.inspector().getByRole('checkbox', { name: '在主畫面顯示' })).toBeVisible()
    for (const name of ['刪除', '變更來源'])
      await expect(panel.inspector().getByRole('button', { name })).toHaveCount(0)
  })

  test('來源剛被別的推桿用掉_說明原因並留在側欄', async ({ panel, page }) => {
    await page.getByRole('button', { name: '新增推桿' }).click()
    const inspector = panel.inspector()
    await inspector.getByRole('button', { name: '手機' }).click()
    await inspector.getByRole('button', { name: '麥克風', exact: true }).click()
    await page.evaluate(() => {
      const { request } = window.fakeCore
      // 在同一瞬間加入，畫面還沒更新
      void request.call(window.fakeCore, 'fader.add', { group: 'phone', source: 'mic' })
      ;[...document.querySelectorAll('aside button')].find((b) => b.textContent!.trim() === '加入')!.dispatchEvent(
        new MouseEvent('click', { bubbles: true }),
      )
    })
    await expect(inspector.getByRole('alert')).toContainText('已經有其他項目使用了')
  })
})

test.describe('推桿的順序', () => {
  test.beforeEach(({ panel }) => panel.startEditing())

  const order = (page: Page) =>
    page.locator('[data-channel]').evaluateAll((channels) => channels.map((one) => (one as HTMLElement).dataset.channel))

  for (const direction of ['vertical', 'horizontal'] as const) {
    test(`${direction} 拖到另一支推桿之後_放開後送出，鎖定的留在原位`, async ({ panel, page }) => {
      await page.evaluate((to) => window.useView('single', to), direction)
      await page.evaluate(() => window.panel.editor.updateFader('f2', { locked: true }))
      const grip = (await panel.channel('f1').getByRole('button', { name: /調整順序/ }).boundingBox())!
      const target = (await panel.channel('f3').boundingBox())!
      await page.mouse.move(grip.x + grip.width / 2, grip.y + grip.height / 2)
      await page.mouse.down()
      await page.mouse.move(target.x + target.width * 0.75, target.y + target.height * 0.75, { steps: 6 })
      await expect.poll(() => order(page)).toEqual(['f3', 'f2', 'f1', 'f4', 'dac'])
      expect((await panel.core()).groups.dac.faders).toEqual(['f1', 'f2', 'f3', 'f4', 'dac'])
      await page.mouse.up()
      await expect.poll(async () => (await panel.core()).groups.dac.faders).toEqual(['f3', 'f2', 'f1', 'f4', 'dac'])
      expect(await order(page)).toEqual(['f3', 'f2', 'f1', 'f4', 'dac'])
      // 拖曳圓點不會改變音量
      expect(await panel.coreLevel('f1')).toBe(-12)
    })
  }

  test('拖曳中按 Esc_恢復原本的順序，仍在編輯', async ({ panel, page }) => {
    const grip = (await panel.channel('f1').getByRole('button', { name: /調整順序/ }).boundingBox())!
    await page.mouse.move(grip.x + grip.width / 2, grip.y + 5)
    await page.mouse.down()
    await page.mouse.move(grip.x + 400, grip.y + 5, { steps: 6 })
    await expect.poll(() => order(page)).not.toEqual(['f1', 'f2', 'f3', 'f4', 'dac'])
    await page.keyboard.press('Escape')
    await page.mouse.up()
    expect(await order(page)).toEqual(['f1', 'f2', 'f3', 'f4', 'dac'])
    await expect(page.getByRole('button', { name: '完成' })).toBeVisible()
  })

  test('在名稱按 Alt + 方向鍵_連續移動並保留焦點', async ({ panel, page }) => {
    const title = panel.channel('f1').locator('.title')
    await title.focus()
    await page.keyboard.press('Alt+ArrowRight')
    await expect.poll(() => order(page)).toEqual(['f2', 'f1', 'f3', 'f4', 'dac'])
    await page.keyboard.press('Alt+ArrowRight')
    await expect.poll(() => order(page)).toEqual(['f2', 'f3', 'f1', 'f4', 'dac'])
    await expect(title).toBeFocused()
    await page.keyboard.press('Alt+ArrowLeft')
    await expect.poll(async () => (await panel.core()).groups.dac.faders).toEqual(['f2', 'f1', 'f3', 'f4', 'dac'])
  })

  test('有隱藏的推桿_移到最後仍在它前面', async ({ panel, page }) => {
    await page.evaluate(() => window.panel.editor.setHidden('f2', true))
    await panel.channel('dac').getByRole('button', { name: /調整順序/ }).focus()
    await page.keyboard.press('ArrowLeft')
    await expect.poll(() => order(page)).toEqual(['f1', 'f3', 'dac', 'f4', 'f2'])
    await page.keyboard.press('ArrowRight')
    await page.keyboard.press('ArrowRight')
    await expect.poll(() => order(page)).toEqual(['f1', 'f3', 'f4', 'dac', 'f2'])
  })
})
