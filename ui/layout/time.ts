const DAY_MS = 86_400_000

/** 以電腦的時區計算日期差，跨午夜就算昨天。 */
function daysBetween(earlier: Date, later: Date): number {
  const day = (date: Date) => Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / DAY_MS
  return day(later) - day(earlier)
}

/** 12 或 24 小時制跟隨電腦設定，不受介面語言影響。 */
export function systemHourCycle(): 'h12' | 'h23' {
  const { hourCycle } = new Intl.DateTimeFormat(undefined, { hour: 'numeric' }).resolvedOptions()
  return hourCycle?.startsWith('h1') ? 'h12' : 'h23'
}

/** 今天只顯示時間；7 天內是「昨天」等加時間；更久顯示日期，跨年才加年份。 */
export function shortTime(time: number, now: number, language: string, hourCycle: 'h12' | 'h23'): string {
  const [date, today] = [new Date(time), new Date(now)]
  const days = daysBetween(date, today)
  const clock = new Intl.DateTimeFormat(language, { hour: 'numeric', minute: '2-digit', hourCycle }).format(date)
  if (days < 1) return clock
  const day =
    days < 7
      ? new Intl.RelativeTimeFormat(language, { numeric: 'auto' }).format(-days, 'day')
      : new Intl.DateTimeFormat(language, {
          year: date.getFullYear() === today.getFullYear() ? undefined : 'numeric',
          month: 'numeric',
          day: 'numeric',
        }).format(date)
  return `${day} ${clock}`
}

export const fullTime = (time: number, language: string, hourCycle: 'h12' | 'h23') =>
  new Intl.DateTimeFormat(language, { dateStyle: 'full', timeStyle: 'short', hourCycle }).format(time)
