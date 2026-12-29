/** 在預覽頁使用自己畫的排法，內容見 tests/fixtures/plain-view.ts。 */
import type { Page } from '@playwright/test'
import { openWithExternal } from './fake-layouts.ts'
import { painted } from './fixtures.ts'

/** 開啟面板，加入提供這些排法的外部插件，並在總覽選用第一種。 */
export async function openWithViews(page: Page, first: string, ...others: string[]) {
  await openWithExternal(page, `window.externalLayouts = [${[first, ...others].join(', ')}]`, /id: '([a-z-]+)'/.exec(first)![1])
  await page.evaluate(() => window.panel.updateSettings({ view: 'overview' }))
  await page.waitForFunction(() => !window.panel.layoutPending)
  await painted(page)
}

/** 畫面上目前是哪一種自己畫的排法；備用的畫面沒有。 */
export const stage = (page: Page) => page.locator('[data-stage]')
