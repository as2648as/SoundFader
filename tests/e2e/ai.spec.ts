import { expect, test } from './fixtures.ts'

test.use({ viewport: { width: 900, height: 700 } })

test.describe('AI 改動', () => {
  test('提案剛出現_先不能同意，避免誤按', async ({ page }) => {
    await page.clock.install()
    await page.evaluate(() => window.fakeCore.propose())
    const accept = page.getByRole('button', { name: '同意並套用' })
    await expect(accept).toBeDisabled()
    await expect(page.getByRole('button', { name: '拒絕' })).toBeEnabled()
    await page.clock.runFor(600)
    await expect(accept).toBeEnabled()
  })

  test('同意後_標示分頁與按鈕，切換過去後標示推桿，復原後消失', async ({ panel, page }) => {
    await page.evaluate(() => window.fakeCore.propose())
    await page.getByRole('button', { name: '同意並套用' }).click()
    const tag = (within: ReturnType<typeof panel.pad>) => within.getByText('AI', { exact: true })
    await expect(tag(panel.pad('meeting'))).toBeVisible()
    const tab = page.getByRole('tab', { name: '虛擬麥克風' })
    await expect(tab.locator('.tint')).toHaveCount(1)
    await tab.click()
    await expect(tag(panel.channel('ai'))).toBeVisible()
    await expect(tab.locator('.tint')).toHaveCount(0)
    await expect(tag(panel.channel('vmic'))).toHaveCount(0)

    await page.getByRole('button', { name: '復原' }).click()
    await expect(panel.channel('ai')).toHaveCount(0)
    await expect(page.getByRole('status')).toHaveCount(0)
    await page.getByRole('button', { name: /^訊息/ }).click()
    await expect(page.getByRole('dialog')).toContainText('已復原，面板回到修改前。')
  })
})

for (const [name, size, outputPosition] of [
  ['清單', { width: 1180, height: 700 }, 'left'],
  ['選擇列展開的清單', { width: 620, height: 700 }, 'auto'],
] as const) {
  test(`同意後_${name}標示改過的輸出，不蓋住名稱`, async ({ page }) => {
    await page.setViewportSize(size)
    await page.evaluate((to) => window.panel.updateSettings({ outputPosition: to }), outputPosition)
    await page.evaluate(() => window.fakeCore.propose())
    await page.getByRole('button', { name: '同意並套用' }).click()
    if (outputPosition === 'auto') await page.locator('[data-opens=outputs]').click()
    const item = page.getByRole('tab', { name: '虛擬麥克風' })
    await expect(item.locator('.tint')).toHaveCount(1)
    await expect(page.locator('[role=tab] .tint')).toHaveCount(1)
    await expect(item.locator('.name')).toHaveText('虛擬麥克風')
  })
}

test('AI 連線設定_選擇等級後可以複製', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await page.locator('footer').getByRole('button', { name: '設定' }).click()
  await page.getByRole('tab', { name: 'AI 工具', exact: true }).click()
  const level = page.getByLabel('AI 工具 (MCP)')
  await expect(level).toHaveValue('off')
  const copy = page.getByRole('button', { name: '複製連線設定' })
  await expect(copy).toHaveCount(0)

  await level.selectOption('編輯前詢問')
  await expect(page.getByText('修改版面或設定前，會先在這個視窗請你同意。')).toBeVisible()
  const access = await page.evaluate(async () => (await window.fakeCore.request('state.get', {})).access)
  expect(access).toEqual({ ai: 'ask' })
  await copy.click()
  await expect(page.getByRole('button', { name: '已複製' })).toBeVisible()
  const copied = JSON.parse(await page.evaluate(() => navigator.clipboard.readText()))
  expect(copied.mcpServers.soundfader.command).toMatch(/soundfader-mcp\.exe$/)
})
