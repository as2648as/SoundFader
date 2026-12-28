/** 在 Web Worker 執行排法：只靠訊息傳資料，沒有畫面，也連不上網路。 */
import layouts from '../../plugins/layouts/layouts.ts'
import type { Action, Input } from '../../ui/layout-plugins/api.ts'
import { createTestCells } from '../../ui/layout-plugins/test-cells.ts'

const PLUGINS = [...layouts, createTestCells()]

export interface Job {
  plugin: string
  input: Input
  /** 有寫時執行編輯動作。 */
  action?: Action
}

onmessage = ({ data: jobs }: MessageEvent<Job[]>) => {
  postMessage(
    jobs.map(({ plugin: id, input, action }) => {
      const plugin = PLUGINS.find((one) => one.id === id)!
      return action ? plugin.change!(input, action) : plugin.arrange(input)
    }),
  )
}
