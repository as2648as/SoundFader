import type { Action, Input, LayoutPlugin, SelectInput } from '../../ui/layout-plugins/api.ts'

/** 執行排法一次；有 `action` 時是編輯動作。 */
export type Job = { plugin: string } & ({ select: SelectInput } | { input: Input; action?: Action })

export function runJob(plugin: LayoutPlugin, job: Job) {
  if ('select' in job) return plugin.select!(job.select)
  return job.action ? plugin.change!(job.input, job.action) : plugin.arrange(job.input)
}
