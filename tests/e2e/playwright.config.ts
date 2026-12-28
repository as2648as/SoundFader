import { defineConfig } from '@playwright/test'
import { edge } from './browser.ts'

export default defineConfig({
  testDir: '.',
  globalSetup: './global-setup.ts',
  outputDir: '../../target/e2e',
  fullyParallel: true,
  // GitHub 的 Windows 是伺服器版，字型和一般電腦不同，截圖一定對不上；這項比對只在開發的電腦執行
  testIgnore: process.env.CI ? 'mockup.spec.ts' : undefined,
  // 每個 worker 各開一個瀏覽器；太多時，電腦忙碌會讓瀏覽器來不及開啟
  workers: process.env.CI ? 2 : 4,
  forbidOnly: true,
  reporter: [['list']],
  // 基準圖由模擬頁產生，不是由目前的畫面產生，見 capture-mockup.ts
  snapshotPathTemplate: '{testDir}/mockup/{arg}{ext}',
  updateSnapshots: 'none',
  use: {
    locale: 'zh-TW',
    timezoneId: 'Asia/Taipei',
    headless: true,
    launchOptions: edge(),
  },
})
