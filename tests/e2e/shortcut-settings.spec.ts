import type { Page } from '@playwright/test'
import { expect, test } from './fixtures.ts'

test.use({ viewport: { width: 1180, height: 800 } })

const openShortcuts = async (page: Page) => {
  await page.getByRole('button', { name: '設定', exact: true }).click()
  await page.getByRole('tab', { name: '快捷鍵' }).click()
}
/** 一個項目的那一列。 */
const row = (page: Page, name: string) => page.getByRole('group', { name, exact: true })
/** 顯示目前按鍵的按鈕，點了可以重新指定。 */
const keysOf = (page: Page, name: string, keys: string) => row(page, name).getByRole('button', { name: `${name} ${keys}`, exact: true })
const saved = (page: Page, id: string) =>
  page.evaluate(async (wanted) => {
    const { features, pads } = await window.fakeCore.request('state.get', {})
    return features.find((one) => one.id === wanted)?.keys ?? pads[wanted]?.shortcut?.keys ?? null
  }, id)
const assign = (page: Page, id: string, keys: string) =>
  page.evaluate((params) => window.fakeCore.request('shortcut.set', params), { id, keys })

const EDIT = '進入或離開編輯版面'
const UNDO = '編輯版面時復原上一步'
const SETTINGS = '開啟設定'

test('點按鍵後按新的組合_立即改變，等待時不執行任何快捷鍵', async ({ page }) => {
  await assign(page, 'settings', 'Ctrl+KeyE')
  await openShortcuts(page)
  await keysOf(page, EDIT, '未設定').click()
  await expect(keysOf(page, EDIT, '請按新的按鍵')).toBeVisible()
  await page.keyboard.down('Control')
  await page.keyboard.down('Shift')
  await expect(keysOf(page, EDIT, 'Ctrl+Shift+…')).toBeVisible()
  await page.keyboard.up('Shift')
  await page.keyboard.press('m')
  await page.keyboard.up('Control')
  await expect(keysOf(page, EDIT, 'Ctrl+M')).toBeFocused()
  expect(await saved(page, 'edit')).toBe('Ctrl+KeyM')
  // 還停在設定頁，沒有開始編輯，也沒有關閉設定
  await keysOf(page, EDIT, 'Ctrl+M').click()
  await page.keyboard.press('Control+e')
  await expect(page.getByRole('tabpanel', { name: '快捷鍵' })).toBeVisible()
})

test('清除與恢復預設_復原可以恢復成 Ctrl+Z，其他的沒有預設', async ({ page }) => {
  await openShortcuts(page)
  await expect(row(page, UNDO).getByRole('button', { name: /恢復預設/ })).toHaveCount(0)
  await row(page, UNDO).getByRole('button', { name: `${UNDO} 清除` }).click()
  await expect(keysOf(page, UNDO, '未設定')).toBeFocused()
  expect(await saved(page, 'undo')).toBeNull()
  await row(page, UNDO).getByRole('button', { name: `${UNDO} 恢復預設 (Ctrl+Z)` }).click()
  await expect(keysOf(page, UNDO, 'Ctrl+Z')).toBeFocused()
  expect(await saved(page, 'undo')).toBe('Ctrl+KeyZ')
  await expect(row(page, EDIT).getByRole('button', { name: /清除|恢復預設/ })).toHaveCount(0)
})

test('按鍵已經有別的用途_說明給誰用，取消時都不變，換過來時原本的變成未設定', async ({ page }) => {
  await openShortcuts(page)
  await keysOf(page, EDIT, '未設定').click()
  await page.keyboard.press('Control+z')
  await expect(page.getByText(`Ctrl+Z 目前用於「${UNDO}」。換過來後，原本的項目會變成未設定。`)).toBeVisible()
  expect(await saved(page, 'edit')).toBeNull()
  await page.getByRole('button', { name: '取消' }).click()
  await expect(page.getByText(/目前用於/)).toHaveCount(0)
  await expect(keysOf(page, UNDO, 'Ctrl+Z')).toBeVisible()
  await keysOf(page, EDIT, '未設定').click()
  await page.keyboard.press('Control+z')
  await page.getByRole('button', { name: '換過來' }).click()
  await expect(keysOf(page, EDIT, 'Ctrl+Z')).toBeFocused()
  await expect(keysOf(page, UNDO, '未設定')).toBeVisible()
})

test('按固定的 Ctrl+R_說明不能使用，不重新載入，也不能換過來', async ({ page }) => {
  await openShortcuts(page)
  await expect(row(page, '重新載入介面')).toContainText('這個快捷鍵是固定的，不能更改。')
  await expect(row(page, '重新載入介面').getByRole('button')).toHaveCount(0)
  await keysOf(page, EDIT, '未設定').click()
  await page.keyboard.press('Control+r')
  await expect(page.getByText('Ctrl+R 固定用於「重新載入介面」，請改用其他按鍵。')).toBeVisible()
  await expect(page.getByRole('button', { name: '換過來' })).toHaveCount(0)
})

test('不能單獨使用的按鍵_說明原因並維持原本的', async ({ page }) => {
  await openShortcuts(page)
  for (const key of ['ArrowUp', 'Enter', 'Space']) {
    await keysOf(page, UNDO, 'Ctrl+Z').click()
    await page.keyboard.press(key)
    await expect(page.getByText('方向鍵、Tab、Enter、空白鍵與 Esc 用來操作畫面，請加上 Ctrl、Alt 或 Win。')).toBeVisible()
    await expect(keysOf(page, UNDO, 'Ctrl+Z')).toBeVisible()
  }
  await keysOf(page, UNDO, 'Ctrl+Z').click()
  await expect(page.getByText(/用來操作畫面/)).toHaveCount(0)
})

test('等待時按 Esc、Tab 或點別的地方_取消，不改變也不離開設定', async ({ page }) => {
  await openShortcuts(page)
  for (const cancel of [
    () => page.keyboard.press('Escape'),
    () => page.keyboard.press('Tab'),
    () => page.getByRole('heading', { name: '自訂按鈕' }).click(),
  ]) {
    await keysOf(page, UNDO, 'Ctrl+Z').click()
    await expect(keysOf(page, UNDO, '請按新的按鍵')).toBeVisible()
    await cancel()
    await expect(keysOf(page, UNDO, 'Ctrl+Z')).toBeVisible()
    await expect(page.getByText(/用來操作畫面/)).toHaveCount(0)
  }
  await expect(page.getByRole('tabpanel', { name: '快捷鍵' })).toBeVisible()
})

test('只用鍵盤_指定、換過來與清除都能完成', async ({ page }) => {
  await openShortcuts(page)
  await keysOf(page, SETTINGS, '未設定').focus()
  await page.keyboard.press('Enter')
  await page.keyboard.press('Control+z')
  await expect(page.getByRole('button', { name: '換過來' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(keysOf(page, SETTINGS, 'Ctrl+Z')).toBeFocused()
  await page.keyboard.press('Shift+Tab')
  await page.keyboard.press('Space')
  await expect(keysOf(page, SETTINGS, '未設定')).toBeFocused()
  await page.keyboard.press('Space')
  await page.keyboard.press('F8')
  await expect(keysOf(page, SETTINGS, 'F8')).toBeFocused()
})

test('自訂按鈕_在側欄指定後列在設定頁，兩邊是同一份，滑鼠提示也看得到', async ({ panel, page }) => {
  await panel.startEditing()
  await panel.pad('micall').click()
  const inspector = panel.inspector()
  await inspector.getByRole('button', { name: '快捷鍵 未設定' }).click()
  await page.keyboard.press('Control+Shift+g')
  await expect(inspector.getByRole('button', { name: '快捷鍵 Ctrl+Shift+G' })).toBeVisible()
  await page.getByRole('button', { name: '完成', exact: true }).click()
  const name = (await panel.core()).pads.micall.text
  await expect(panel.pad('micall')).toHaveAttribute('title', `${name} (Ctrl+Shift+G)`)
  await openShortcuts(page)
  const pads = page.getByRole('heading', { name: '自訂按鈕' })
  await expect(pads).toBeVisible()
  await keysOf(page, name, 'Ctrl+Shift+G').click()
  await page.keyboard.press('g')
  await expect(keysOf(page, name, 'G')).toBeVisible()
  // 清除後仍然列出，可以馬上重新指定
  await row(page, name).getByRole('button', { name: `${name} 清除` }).click()
  await expect(keysOf(page, name, '未設定')).toBeFocused()
  expect(await saved(page, 'micall')).toBeNull()
})

test('編輯版面時改快捷鍵_算一步，可以復原', async ({ panel, page }) => {
  await panel.startEditing()
  await panel.pad('micall').click()
  await panel.inspector().getByRole('button', { name: '快捷鍵 未設定' }).click()
  await page.keyboard.press('F9')
  await expect(panel.inspector().getByRole('button', { name: '快捷鍵 F9' })).toBeVisible()
  await page.getByRole('button', { name: /^復原上一步/ }).click()
  await expect(panel.inspector().getByRole('button', { name: '快捷鍵 未設定' })).toBeVisible()
})

test.describe('在其他程式中也有效', () => {
  const GLOBAL = '在其他程式中也有效'
  const toggle = (page: Page, name: string) => row(page, name).getByRole('switch', { name: `${name} ${GLOBAL}` })
  const reach = (page: Page, id: string) =>
    page.evaluate(async (wanted) => {
      const { features, pads } = await window.fakeCore.request('state.get', {})
      return (features.find((one) => one.id === wanted) ?? pads[wanted].shortcut)?.global
    }, id)

  test('本身的功能_沒有按鍵時不顯示，預設關閉，只用鍵盤也能打開', async ({ page }) => {
    await openShortcuts(page)
    await expect(toggle(page, EDIT)).toHaveCount(0)
    await keysOf(page, EDIT, '未設定').click()
    await page.keyboard.press('Control+Alt+e')
    await expect(toggle(page, EDIT)).not.toBeChecked()
    await page.keyboard.press('Tab')
    await page.keyboard.press('Space')
    await expect(toggle(page, EDIT)).toBeChecked()
    expect(await reach(page, 'edit')).toBe(true)
    await page.keyboard.press('Space')
    await expect(toggle(page, EDIT)).not.toBeChecked()
    expect(await reach(page, 'edit')).toBe(false)
  })

  test('自訂按鈕_在側欄用同一個開關', async ({ panel, page }) => {
    await assign(page, 'micall', 'Ctrl+Alt+KeyM')
    await panel.startEditing()
    await panel.pad('micall').click()
    await panel.inspector().getByRole('checkbox', { name: GLOBAL }).check()
    await expect.poll(() => reach(page, 'micall')).toBe(true)
  })

  test('不能在其他程式中使用的_不顯示開關，設定頁與側欄相同', async ({ panel, page }) => {
    await assign(page, 'edit', 'KeyE')
    await assign(page, 'mute', 'Ctrl+KeyM')
    await assign(page, 'restart', 'Ctrl+KeyG')
    await assign(page, 'listen', 'Ctrl+KeyL')
    await assign(page, 'micall', 'Ctrl+KeyK')
    const { pads } = await panel.core()
    await openShortcuts(page)
    await expect(toggle(page, pads.micall.text)).toBeVisible()
    for (const name of [EDIT, '滑鼠指著的推桿靜音', UNDO, '重新載入介面', pads.restart.text, pads.listen.text]) {
      await expect(row(page, name)).toBeVisible()
      await expect(row(page, name)).not.toContainText(GLOBAL)
    }
    await page.keyboard.press('Escape')
    await panel.startEditing()
    await panel.pad('restart').click()
    await expect(panel.inspector().getByRole('button', { name: '快捷鍵 Ctrl+G' })).toBeVisible()
    await expect(panel.inspector()).not.toContainText(GLOBAL)
  })

  test('打開後換成打字用的按鍵_說明原因並維持原本的', async ({ page }) => {
    await page.evaluate(() => window.fakeCore.request('shortcut.set', { id: 'edit', keys: 'F13', global: true }))
    await openShortcuts(page)
    await keysOf(page, EDIT, 'F13').click()
    await page.keyboard.press('e')
    await expect(page.getByText(/按鍵須包含 Ctrl、Alt 或 Win/)).toBeVisible()
    await expect(keysOf(page, EDIT, 'F13')).toBeVisible()
    await expect(toggle(page, EDIT)).toBeChecked()
  })

  test('按鍵已經由其他程式使用_說明沒有生效，換一組後消失', async ({ page }) => {
    await page.evaluate(() => {
      window.fakeCore.takenKeys.add('Ctrl+Alt+KeyE')
      return window.fakeCore.request('shortcut.set', { id: 'edit', keys: 'Ctrl+Alt+KeyE', global: true })
    })
    await openShortcuts(page)
    const reason = page.getByText('目前在其他程式中沒有生效。這組按鍵已經由 Windows 或其他程式使用，請改用其他按鍵。')
    await expect(reason).toBeVisible()
    await keysOf(page, EDIT, 'Ctrl+Alt+E').click()
    await page.keyboard.press('Control+Alt+f')
    await expect(reason).toHaveCount(0)
    await expect(toggle(page, EDIT)).toBeChecked()
  })

  test('打開後按鈕加上確認_開關消失', async ({ panel, page }) => {
    await page.evaluate(async () => {
      await window.fakeCore.request('shortcut.set', { id: 'outall', keys: 'F13', global: true })
      const { pads } = await window.fakeCore.request('state.get', {})
      await window.panel.editor.updatePad('outall', { function: { ...pads.outall.function, confirm: true } })
    })
    const name = (await panel.core()).pads.outall.text
    await openShortcuts(page)
    await expect(row(page, name)).toBeVisible()
    await expect(toggle(page, name)).toHaveCount(0)
  })

  test('等待新的按鍵時_先停用已經在其他程式中有效的', async ({ page }) => {
    const isRecording = () => page.evaluate(() => window.fakeCore.isRecording)
    await openShortcuts(page)
    await keysOf(page, EDIT, '未設定').click()
    await expect.poll(isRecording).toBe(true)
    await page.keyboard.press('F9')
    await expect.poll(isRecording).toBe(false)
    await keysOf(page, EDIT, 'F9').click()
    await expect.poll(isRecording).toBe(true)
    await page.keyboard.press('Control+r')
    await expect.poll(isRecording).toBe(false)
  })
})

for (const [width, height] of [[400, 428], [620, 428], [1180, 800]] as const) {
  for (const language of ['zh-TW', 'zh-CN', 'ja', 'en'] as const) {
    test(`${width} × ${height} ${language}_每一列與換過來的選項都不超出、不重疊`, async ({ panel, page }) => {
      await page.setViewportSize({ width, height })
      await page.evaluate((to) => window.panel.updateSettings({ language: to }), language)
      for (const [id, keys] of [['edit', 'Ctrl+Alt+Shift+Win+NumpadMultiply'], ['listen', 'Ctrl+Alt+Shift+MediaTrackPrevious']]) await assign(page, id, keys)
      const check = (scope: string) =>
        page.evaluate((selector) => {
          const area = document.querySelector<HTMLElement>(selector)!
          const problems = area.scrollWidth > area.clientWidth ? ['出現橫向捲軸'] : []
          const { left, right } = area.getBoundingClientRect()
          for (const field of area.querySelectorAll('.shortcut, [data-shortcut]')) {
            const parts = [...field.querySelectorAll('.title, .field > span:first-child, button, kbd, label')].map((one) => one.getBoundingClientRect())
            // 選項那一列也有名稱，只看第一列的
            const [name, ...controls] = parts
            if (name.height > 80) problems.push(`${field.textContent} 的名稱被擠成 ${name.height}px 高`)
            for (const box of controls) {
              if (box.left < left || box.right > right) problems.push(`${field.textContent} 超出`)
              if (box.left < name.right && box.top < name.bottom) problems.push(`${field.textContent} 重疊`)
            }
          }
          return problems
        }, scope)
      await page.locator('footer [data-tour=settings]').click()
      // 窄視窗要先打開頁面清單
      if (await page.locator('.bar').isVisible()) await page.locator('.bar [data-pages]').click()
      await page.locator('[data-page=shortcuts]').click()
      // 第一個項目換成已經給復原用的按鍵，同時看得到最長的說明與選項
      await page.locator('[data-shortcut] .keys').first().click()
      await page.keyboard.press('Control+z')
      await expect(page.locator('[data-shortcut=edit]').getByRole('button')).toHaveCount(4)
      expect(await check('[role=tabpanel]')).toEqual([])
      await page.locator('footer [data-tour=settings]').click()
      await page.evaluate(() => {
        window.panel.editor.enter()
        window.panel.editor.select({ kind: 'pad', id: 'listen' })
      })
      await expect(panel.inspector().locator('.shortcut')).toBeVisible()
      expect(await check('aside')).toEqual([])
    })
  }
}
