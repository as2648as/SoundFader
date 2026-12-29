/** 有元件在畫面上時才加入樣式表；回傳移除的函式。內容安全政策會擋下 `<style>`，所以用 adoptedStyleSheets。 */
export function createSheet(css: string): () => () => void {
  let sheet: CSSStyleSheet | null = null
  let users = 0
  return () => {
    if (css === '') return () => {}
    if (!sheet) {
      sheet = new CSSStyleSheet()
      sheet.replaceSync(css)
    }
    if (users++ === 0) document.adoptedStyleSheets.push(sheet)
    return () => {
      if (--users === 0) document.adoptedStyleSheets = document.adoptedStyleSheets.filter((one) => one !== sheet)
    }
  }
}
