/** 執行外部排法的合格測試；由 check-plugin.ts 啟動，太久沒有動靜時會被結束。 */
import { parentPort, workerData } from 'node:worker_threads'
import type { Layout, LayoutPlugin } from '../ui/layout-plugins/api.ts'
import { CHECKS } from '../ui/layout-plugins/conformance.ts'
import { readLayouts } from '../ui/layout-plugins/read.ts'
import { timed } from '../ui/layout/arranging.ts'
import type { Finding } from './check-styles.ts'
import { importModule } from './import-module.ts'

export interface Start {
  plugin: string
  code: string
  /** 每次執行排法就加 1。 */
  beats: Int32Array
}

export type Message = Finding | { running: string }

const { plugin, code, beats } = workerData as Start
const send = (message: Message) => parentPort!.postMessage(message)

/** 記下還在動，並套用畫面的時限。 */
function watched<T>(run: () => T): T {
  Atomics.add(beats, 0, 1)
  return timed(run)
}

const watch = (layout: LayoutPlugin): LayoutPlugin => ({
  ...layout,
  ...(layout.select && { select: (input) => watched(() => layout.select!(input)) }),
  arrange: (input) => watched(() => layout.arrange(input)),
  ...(layout.change && { change: (input, action) => watched(() => layout.change!(input, action)) }),
})

/** 從文字載入，匯入其他檔案時會失敗，和在 SoundFader 裡一樣。 */
const load = async () =>
  readLayouts(plugin, await importModule(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`))

let layouts: Layout[] = []
try {
  layouts = await load()
  send({ name: '載入排法', problems: [] })
} catch (error) {
  send({ name: '載入排法', problems: [String(error)] })
}
// 自己畫的排法沒有固定的規則，這裡只檢查宣告的內容
for (const layout of layouts.filter((one) => 'arrange' in one).map(watch)) {
  for (const { name, run } of CHECKS) {
    const title = `${layout.name['zh-TW'] ?? layout.name.en}：${name}`
    send({ running: title })
    send({ name: title, problems: run(layout) })
  }
}
