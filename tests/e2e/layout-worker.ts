/** 在 Web Worker 執行排法：只靠訊息傳資料，沒有畫面，也連不上網路。 */
import demo from '../../plugins/demo/layouts.ts'
import layouts from '../../plugins/layouts/arranged.ts'
import { createTestCells } from '../../ui/layout-plugins/test-cells.ts'
import { runJob, type Job } from './layout-job.ts'

const PLUGINS = [...layouts, ...demo, createTestCells()]

onmessage = ({ data: jobs }: MessageEvent<Job[]>) => {
  postMessage(jobs.map((job) => runJob(PLUGINS.find(({ id }) => id === job.plugin)!, job)))
}
