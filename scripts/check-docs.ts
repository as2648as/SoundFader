// 首頁與文件裡指到 repo 內的連結、圖片與章節都要存在。外部網址不檢查，檢查時才不需要網路。
import { existsSync, readdirSync, readFileSync } from 'node:fs'
import path from 'node:path'

/** 去掉程式碼，裡面的不是連結也不是標題；行數不變，才能回報在第幾行。 */
const withoutCode = (text: string) =>
  text
    .replace(/^( *)(```+)[^\n]*\n[\s\S]*?^ *\2`*[ \t]*$/gm, (block) => block.replace(/[^\n]/g, ''))
    .replace(/`[^`\n]*`/g, (code) => ' '.repeat(code.length))

/** 和 GitHub 產生的章節代號相同；重複的標題從第二個開始加上 -1、-2。 */
export function anchorsOf(markdown: string): Set<string> {
  const anchors = new Set<string>()
  const used = new Map<string, number>()
  const plain = markdown.replace(/^( *)(```+)[^\n]*\n[\s\S]*?^ *\2`*[ \t]*$/gm, '')
  for (const [, title] of plain.matchAll(/^#{1,6} +(.+?)(?: +#+)? *$/gm)) {
    const text = title.replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1').replace(/<[^>]+>/g, '')
    const slug = text.trim().toLowerCase().replace(/[^\p{L}\p{M}\p{N}\p{Pc}\- ]/gu, '').replaceAll(' ', '-')
    const count = used.get(slug) ?? 0
    used.set(slug, count + 1)
    anchors.add(count === 0 ? slug : `${slug}-${count}`)
  }
  return anchors
}

export interface Link {
  line: number
  target: string
}

/** Markdown 與 HTML 寫的連結與圖片。 */
export function linksOf(markdown: string): Link[] {
  return withoutCode(markdown)
    .split(/\r?\n/)
    .flatMap((text, index) =>
      [...text.matchAll(/\]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)|\b(?:href|src|srcset)="([^"\s]+)[^"]*"/g)].map(([, link, attribute]) => ({
        line: index + 1,
        target: link ?? attribute,
      })),
    )
}

/** `read` 傳回檔案內容，資料夾是空字串，不存在時是 null；路徑都相對於 repo 根目錄、以斜線分隔。 */
export function findBrokenLinks(file: string, read: (file: string) => string | null): string[] {
  return linksOf(read(file) ?? '').flatMap(({ line, target }) => {
    if (/^([a-z][a-z\d+.-]*:|\/\/)/i.test(target)) return []
    const [name, anchor] = decodeURIComponent(target).split('#')
    const wanted = name === '' ? file : path.posix.normalize(path.posix.join(path.posix.dirname(file), name))
    const text = wanted.startsWith('../') ? null : read(wanted)
    if (text === null) return [`${file}:${line}：找不到「${target}」`]
    return anchor && wanted.endsWith('.md') && !anchorsOf(text).has(anchor) ? [`${file}:${line}：沒有「${target}」這一節`] : []
  })
}

function main() {
  const root = path.dirname(import.meta.dirname)
  const files = [
    ...readdirSync(root).filter((name) => name.endsWith('.md')),
    ...readdirSync(path.join(root, 'docs'), { recursive: true, encoding: 'utf8' })
      .filter((name) => name.endsWith('.md'))
      .map((name) => `docs/${name.replaceAll('\\', '/')}`),
  ]
  const problems = files.flatMap((file) =>
    findBrokenLinks(file, (wanted) => {
      const full = path.join(root, wanted)
      if (!existsSync(full)) return null
      return wanted.endsWith('.md') ? readFileSync(full, 'utf8') : ''
    }),
  )
  if (problems.length > 0) {
    console.error(`文件的連結或圖片不存在：\n  ${problems.join('\n  ')}`)
    process.exitCode = 1
  } else {
    console.log(`文件連結檢查通過 (${files.length} 個檔案)`)
  }
}

if (import.meta.main) main()
