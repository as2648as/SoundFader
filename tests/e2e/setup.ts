import type { Page } from '@playwright/test'
import { pathToFileURL } from 'node:url'
import { PREVIEW_FILE } from '../../scripts/build-preview.ts'
import type { Direction, OptionValue } from '../../ui/layout-plugins/api.ts'
import type { StillLevels } from '../../ui/state/fake/core.ts'

/** 訊息顯示的時間固定，截圖才會相同。 */
export const NOW = new Date('2026-12-28T10:30:00+08:00')

/** 兩邊都關閉動畫，靜音鈕的明暗才不會停在不同階段。 */
export const PAGE = { locale: 'zh-TW', timezoneId: 'Asia/Taipei', reducedMotion: 'reduce' } as const

export const screenshotOptions = { animations: 'disabled', caret: 'hide', scale: 'css' } as const

declare global {
  interface Window {
    /** 等教學出現，再按幾次「下一步」。 */
    tourStep: (presses: number) => Promise<void>
    /** 選一種排法並改它的選項；沒寫插件時是內建的。 */
    useLayout: (layout: string, options?: Record<string, OptionValue>) => void
    /**
     * 用清單一次看一個輸出，或群組並列。並列時沿用目前的排法，目前是清單時用依序排列；
     * 方向由每種排法各記一份，並列的一起改，換排法時才會相同。
     */
    useView: (view: 'single' | 'overview', direction?: Direction) => void
  }
}

/** 只有介面的預覽頁。 */
export const PANEL_URL = `${pathToFileURL(PREVIEW_FILE)}?bare`
/** 系統匣的小面板。 */
export const FLYOUT_URL = `${pathToFileURL(PREVIEW_FILE)}?flyout`

/** 在預覽頁載入前加上測試用的入口；頁面裡的 iframe 也有。 */
export async function preparePanel(page: Page, levels: StillLevels = {}) {
  await page.addInitScript(() => {
    const LIST = 'soundfader.layouts/list'
    /** 還沒用過的從預設的方向開始，不沿用原本那一種的，截圖才不受順序影響。 */
    const usual = (id: string): Record<string, OptionValue> => {
      const direction = window.panel.layouts.find((one) => one.id === id)?.options?.find((one) => one.id === 'direction')
      return direction && !(id in window.panel.settings.layoutOptions) ? { direction: direction.default } : {}
    }
    window.useLayout = (layout, options = {}) => {
      const id = layout.includes('/') ? layout : `soundfader.layouts/${layout}`
      window.panel.updateSettings({ layout: id, layoutOptions: { [id]: { ...usual(id), ...options } } })
    }
    window.useView = (view, direction) => {
      if (view === 'single') return window.useLayout('list', direction && { direction })
      const { panel } = window
      const turning = [...new Set([...panel.layouts, panel.look.layout])].filter(({ id, options }) => id !== LIST && options?.some(({ id }) => id === 'direction'))
      panel.updateSettings({
        layout: panel.settings.layout === LIST ? 'soundfader.layouts/flow' : panel.settings.layout,
        layoutOptions: Object.fromEntries(
          turning.map(({ id }) => [id, direction ? { direction } : usual(id)]),
        ),
      })
    }
  })
  await page.addInitScript(() => {
    window.tourStep = async (presses) => {
      // 位置在下一次繪製時才量得到
      const painted = async () => {
        for (let frame = 0; frame < 3; frame++) await new Promise(requestAnimationFrame)
      }
      await painted()
      for (; presses > 0; presses--) {
        document.querySelector<HTMLElement>('[data-tour-step] .primary')!.click()
        await painted()
      }
      // 焦點會自動回到「下一步」；截圖時模擬頁沒有焦點框
      document.querySelector<HTMLElement>('[data-tour-step] .primary')!.style.outline = 'none'
    }
  })
  await page.addInitScript((still) => (window.stillLevels = still), levels)
}

/** 開啟只有介面的預覽頁，並等到畫面出現。 */
export async function openPanel(page: Page, levels: StillLevels = {}) {
  await preparePanel(page, levels)
  await page.goto(PANEL_URL)
  await page.locator('[data-channel]').first().waitFor()
}
