/** 樣式的合格測試：沒有問題的都要通過，壞掉的一定要說出原因，寫插件的人才知道要改哪裡。 */
import { expect, test } from '@playwright/test'
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import path from 'node:path'
import { buildStyles } from '../../scripts/build-plugin.ts'
import { checkStyles, type Finding } from '../../scripts/check-styles.ts'
import { plainCompact, plainStyle, styleModule } from './fake-styles.ts'

const ID = 'com.example.styles'
const root = path.join(import.meta.dirname, '../..')
const problemsOf = (findings: Finding[]) => findings.flatMap(({ name, problems }) => problems.map((problem) => `${name}：${problem}`))

test.describe.configure({ timeout: 120_000 })

test('主程式的備用樣式_全部通過', async ({ page }) => {
  const findings = await checkStyles(page, ID, null)
  expect(problemsOf(findings)).toEqual([])
  expect(findings.length).toBeGreaterThan(8)
})

test('內建樣式_全部通過', async ({ page }) => {
  const code = await buildStyles(path.join(import.meta.dirname, '../../plugins/styles'), 'styles.js')
  expect(problemsOf(await checkStyles(page, 'soundfader.styles', code))).toEqual([])
})

test('範例插件的樣式_全部通過', async ({ page }) => {
  const code = await buildStyles(path.join(root, 'plugins/demo'), 'styles.js')
  expect(problemsOf(await checkStyles(page, 'soundfader.demo', code))).toEqual([])
})

test('文件的範例_照步驟存成檔案並打包後通過檢查', async ({ page }) => {
  const text = readFileSync(path.join(root, 'docs/style-plugins.md'), 'utf8')
  const example = (language: string) =>
    new RegExp(`^ *\`\`\`${language}\\r?\\n([\\s\\S]*?)^ *\`\`\``, 'm').exec(text)![1].replaceAll('<SoundFader 原始碼>', root.replaceAll('\\', '/'))
  const dir = mkdtempSync(path.join(tmpdir(), 'soundfader-docs-'))
  try {
    writeFileSync(path.join(dir, 'Simple.svelte'), example('svelte'))
    writeFileSync(path.join(dir, 'styles.ts'), example('ts'))
    expect(problemsOf(await checkStyles(page, ID, await buildStyles(dir, 'styles.js')))).toEqual([])
  } finally {
    rmSync(dir, { recursive: true, force: true })
  }
})

test('用 Svelte 寫的樣式_只有會拋出錯誤的選項不合格', async ({ page }) => {
  const code = await buildStyles(path.join(import.meta.dirname, '../fixtures/neon'), 'styles.js')
  const problems = problemsOf(await checkStyles(page, ID, code))
  expect(problems.filter((problem) => !problem.includes('breaks 是 true'))).toEqual([])
  expect(problems.join('\n')).toContain('故障')
})

test('不使用 Svelte 的樣式_全部通過', async ({ page }) => {
  expect(problemsOf(await checkStyles(page, ID, styleModule(plainStyle())))).toEqual([])
})

test('只有精簡形式的樣式_全部通過', async ({ page }) => {
  const style = plainStyle({ more: plainCompact("root.style.opacity = channel.silent ? '0.5' : ''") }).replace('full:', 'unused:')
  expect(problemsOf(await checkStyles(page, ID, styleModule(style)))).toEqual([])
})

for (const [name, code, reason] of [
  ['沒有放上靜音', styleModule(plainStyle({ before: 'parts.mute.remove(); delete parts.mute; parts.mute = document.createElement("button"); const kept = controls.mute; controls.mute = undefined; stops.push(() => (controls.mute = kept)); delete controls.mute;' })), '沒有放上靜音'],
  ['名稱看不見', styleModule(plainStyle({ update: 'parts.title.style.visibility = "hidden"' })), '看不見名稱'],
  ['按鈕太小', styleModule(plainStyle({ update: 'parts.mute.style.width = "12px"' })), '靜音 (controls.mute)只有 12 x'],
  ['操作區被蓋住', styleModule(plainStyle({ after: 'const lid = document.createElement("b"); Object.assign(lid.style, { position: "absolute", inset: "0" }); root.style.position = "relative"; root.append(lid)' })), '被別的元素蓋住'],
  ['超出位置', styleModule(plainStyle({ update: 'parts.title.style.minWidth = "500px"' })), '名稱超出'],
  ['放上時拋出錯誤', styleModule(plainStyle({ before: 'throw new Error("壞掉")' })), '壞掉'],
  ['更新音量時拋出錯誤', styleModule(plainStyle({ after: 'stops.push(meter.watch(() => { throw new Error("畫不出來") })(root))' })), '畫不出來'],
  ['看不出過載', styleModule(plainStyle({ before: 'cover.remove()', update: 'root.style.color = ""' })), '過載和平常看起來一樣'],
  ['看不出靜音', styleModule(plainStyle({ update: 'parts.mute.style.background = ""' })), '靜音和平常看起來一樣'],
  ['使用無限動畫', styleModule(plainStyle({ after: 'root.animate([{ opacity: 1 }, { opacity: 0.9 }], { duration: 500, iterations: Infinity })' })), '無限動畫'],
  ['更新音量時改變高度', styleModule(plainStyle({ after: 'stops.push(meter.watch((level) => (parts.level.style.paddingTop = level * 9 + "px"))(root))' })), '次版面'],
  ['關閉動畫後仍然閃動', styleModule(plainStyle({ after: 'let n = 0, next = 0; const blink = () => { root.style.opacity = n++ % 2 ? "1" : "0.9"; next = requestAnimationFrame(blink) }; blink(); stops.push(() => cancelAnimationFrame(next))' })), '仍持續變化'],
  ['用 style 元素加入樣式', styleModule(plainStyle({ after: 'const css = document.createElement("style"); css.textContent = ".x{color:red}"; root.append(css)' })), '內容安全政策'],
  ['移除後留下樣式表', styleModule(plainStyle({ after: 'document.adoptedStyleSheets.push(new CSSStyleSheet())' })), '樣式表還在'],
  ['沒有匯出陣列', 'export const styles = []', 'export default'],
  ['沒有建置就使用元件', "export default [{ api: 1, id: 'a', name: { en: 'A' }, solo: 'button', full: { size: () => ({ min: [50, 200], natural: [50, 200] }), component() {} } }]", 'pnpm build:styles'],
  ['精簡看不出靜音', styleModule(plainStyle({ more: plainCompact() })), '精簡：靜音和平常看起來一樣'],
  ['精簡沒有放上操作區', styleModule(plainStyle({ more: plainCompact('', false) })), '沒有放上操作區'],
  ['大小不是數字', styleModule(plainStyle({ size: '{ min: [50, NaN], natural: [50, 200] }' })), 'size'],
  ['沒有打包成一個檔案', "import './a.js'\nexport default []", './a.js'],
] as const) {
  test(`${name}_說明原因`, async ({ page }) => {
    expect(problemsOf(await checkStyles(page, ID, code)).join('\n')).toContain(reason)
  })
}

test('載入時不會結束_停下並說明原因', async ({ page }) => {
  expect(problemsOf(await checkStyles(page, ID, 'for (;;);', 1000)).join('\n')).toContain('無窮迴圈')
})
