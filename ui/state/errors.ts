/** 比紀錄檔一則的上限長一點；更長的不必送。 */
const MAX_TEXT = 8000

/** 錯誤的訊息與位置；不是 Error 時只有內容。 */
function describe(error: unknown): string {
  if (!(error instanceof Error)) return String(error)
  const title = `${error.name}: ${error.message}`
  // Chromium 的 stack 開頭就是訊息，建立後才改的訊息不在裡面
  return error.stack?.includes(error.message) ? error.stack : `${title}\n${error.stack ?? ''}`
}

/** 把沒有處理的例外與 Promise 錯誤送出去；瀏覽器照常印在主控台。 */
export function watchErrors(target: EventTarget, send: (text: string) => void) {
  const report = (text: string) => send(text.trim().slice(0, MAX_TEXT))
  target.addEventListener('error', (event) => {
    const { error, message, filename, lineno, colno } = event as ErrorEvent
    report(error instanceof Error ? describe(error) : `${message} (${filename}:${lineno}:${colno})`)
  })
  target.addEventListener('unhandledrejection', (event) => {
    report(`Unhandled rejection: ${describe((event as PromiseRejectionEvent).reason)}`)
  })
}
