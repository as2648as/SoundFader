// 把樣式插件的原始碼打包成 plugin.json 寫的那一個檔案，資料夾就能直接加入 SoundFader。
// 用法：pnpm build:styles <插件資料夾>；原始碼和 plugin.json 放在一起，例如 styles.js 由 styles.ts 產生。
import { readFileSync, writeFileSync } from 'node:fs'
import path from 'node:path'
import { buildStyles } from './build-plugin.ts'

const [folder] = process.argv.slice(2)
if (!folder) throw new Error('請指定插件的資料夾')
const source = path.resolve(folder)
const { styles } = JSON.parse(readFileSync(path.join(source, 'plugin.json'), 'utf8'))
if (typeof styles !== 'string') throw new Error('plugin.json 沒有寫 styles')
const file = path.join(source, styles)
writeFileSync(file, await buildStyles(source, styles))
console.log(file)
