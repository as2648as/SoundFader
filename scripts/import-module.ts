/**
 * 在 Node 載入插件在畫面裡執行的檔案，用來讀取宣告的內容。
 * 打包進去的 Svelte 載入時就會讀這些瀏覽器的物件；只在載入期間提供，之後使用畫面仍然會出錯。
 */
export async function importModule(url: string): Promise<unknown> {
  class Node {
    get firstChild() {
      return null
    }
    get nextSibling() {
      return null
    }
  }
  const browser = { window: globalThis, document: {}, Node, Element: class extends Node {}, Text: class extends Node {} }
  Object.assign(globalThis, browser)
  try {
    return await import(/* @vite-ignore */ url)
  } finally {
    for (const name of Object.keys(browser)) Reflect.deleteProperty(globalThis, name)
  }
}
