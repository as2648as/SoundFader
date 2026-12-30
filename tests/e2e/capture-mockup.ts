/**
 * 由模擬頁產生比對用的基準圖：node tests/e2e/capture-mockup.ts <模擬頁的路徑> [只產生名稱開頭相同的]
 * 模擬頁是設計介面時用的單一 HTML 檔，不在這個 repo。改版後要重跑一次；基準圖不能改用目前的畫面產生，否則比對就沒有意義。
 */
import { chromium } from '@playwright/test'
import { mkdirSync, readFileSync, rmSync } from 'node:fs'
import path from 'node:path'
import { edge } from './browser.ts'
import { SCENES } from './scenes.ts'
import { NOW, PAGE, screenshotOptions } from './setup.ts'

const [, , source, prefix = ''] = process.argv
if (!source) throw new Error('請提供模擬頁的路徑')

const LOOP = /let last=0;\(function loop\(t\)\{.*\}\)\(0\);/
const EXPOSE = `window.mockup={get state(){return S},actions:ACT,post,syncWindows:syncWs,addManyOutputs:many,press,layout:(k,o)=>{go62(k);Object.assign(O(),o)},style:(k,o)=>{go64(k);Object.assign(sets64[cur64],o)},render:()=>{
for(const id in window.stillLevels){const l=window.stillLevels[id],k=outOf(id)?'M:'+id:id;for(const[n,v]of[[k,Math.max(...l)],[k+':0',l[0]],[k+':1',l[1]]]){shown[n]=v;peak[n]={v,t:0}}}render()}};window.mockup.render();`

const html = readFileSync(source, 'utf8')
if (!LOOP.test(html)) throw new Error('模擬頁的音量表寫法改變了，要更新 capture-mockup.ts')
// 移除持續變動的模擬電平，改用固定的音量
// 模擬頁的設定頁把這個插件寫成另一個名稱，正式版只有一個名稱
const page = html.replace(LOOP, () => EXPOSE).replace(/ws_n:\[[^\]]*\]/, "ws_n:['Windows','Windows','Windows','Windows']")

/** 去掉模擬桌面，讓視窗剛好填滿頁面。 */
const WINDOW_ONLY = `
  html, body, .wall, #win { width: 100% !important; height: 100% !important; }
  html, body, .wall { margin: 0 !important; padding: 0 !important; }
  #win { border: 0 !important; border-radius: 0 !important; min-width: 0 !important; min-height: 0 !important; }
  .wall { min-width: 0 !important; border-radius: 0 !important; }
  #win { left: 0 !important; top: 0 !important; box-shadow: none !important; }
  .sim, .icons, .task, .eg, #rsz { display: none !important; }
`

const output = path.join(import.meta.dirname, 'mockup')
const scenes = SCENES.filter((scene) => scene.name.startsWith(prefix))
if (!prefix) rmSync(output, { recursive: true, force: true })
mkdirSync(output, { recursive: true })

/** 同時開太多分頁會變慢，「再按一次確認」這類有時限的狀態會在截圖前消失。 */
const TABS = 6
const batches = Array.from({ length: Math.ceil(scenes.length / TABS) }, (_, index) =>
  scenes.slice(index * TABS, (index + 1) * TABS),
)

const browser = await chromium.launch({ ...edge(), headless: true })
for (const batch of batches) await Promise.all(
  batch.map(async ({ name, width, height, levels, mockup, click, withoutToolbar }) => {
    const tab = await browser.newPage({ viewport: { width, height }, ...PAGE })
    await tab.clock.setFixedTime(NOW)
    await tab.addInitScript((still) => {
      window.stillLevels = still
      // 截圖時會收到大小改變的事件，模擬頁有群組折疊時會用補位後的版面重算列高，和重新繪製的結果不同
      window.addEventListener('resize', (event) => event.stopImmediatePropagation())
    }, levels)
    await tab.route('http://mockup/', (route) => route.fulfill({ contentType: 'text/html', body: page }))
    await tab.goto('http://mockup/')
    await tab.addStyleTag({ content: WINDOW_ONLY })
    await tab.evaluate(() => (window.mockup.state.bg = 'solid'))
    await tab.evaluate(mockup)
    await tab.evaluate(() => window.mockup.render())
    if (click) await tab.click(click.mockup, { button: click.button })
    await tab.mouse.move(0, 0)
    await tab.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
    const mask = withoutToolbar ? [tab.locator('.foot')] : []
    await tab.screenshot({ path: path.join(output, `${name}.png`), mask, ...screenshotOptions })
    await tab.close()
  }),
)
await browser.close()
console.log(`已產生 ${scenes.length} 張基準圖`)
