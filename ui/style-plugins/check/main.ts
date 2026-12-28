/** 合格測試的頁面。由 scripts/check-styles.ts 建置並開啟，一步一步呼叫，停住時才知道是哪一項。 */
import { mount } from 'svelte'
import '../../styles/base.css'
import { FALLBACK_STYLE } from '../../components/fader/fallback.ts'
import type { ReadyStyle } from '../api.ts'
import { readStyles } from '../read.ts'
import { StyleChecks } from './checks.svelte.ts'
import type {} from './page.ts'
import Stage from './Stage.svelte'

const checks = new StyleChecks()
mount(Stage, { target: document.getElementById('app')!, props: { board: checks.board, stage: checks, onfail: checks.onfail } })

let styles: ReadyStyle[] = []

window.styleCheck = {
  async load(plugin, code) {
    if (code === null) styles = [FALLBACK_STYLE]
    else {
      const url = URL.createObjectURL(new Blob([code], { type: 'text/javascript' }))
      styles = readStyles(plugin, await import(/* @vite-ignore */ url))
    }
    return styles.map(({ name }) => name['zh-TW'] ?? name.en)
  },
  names: () => checks.checks.map(({ name }) => name),
  run: (style, check) => checks.checks[check].run(styles[style]),
  optionNames: (style) => checks.optionNames(styles[style]),
  prepareMeters: (style, options) => checks.prepareMeters(styles[style], options),
  async moveMeters(times) {
    for (let step = 0; step < times; step++) {
      checks.move(8 * Math.sin(step))
      await new Promise((done) => requestAnimationFrame(done))
    }
  },
  checkStill: (style) => checks.checkStill(styles[style]),
}
