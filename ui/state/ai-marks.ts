import type { Jump, Message, Settings } from './api.ts'

/** 標示在被 AI 改過的推桿、群組與按鈕上。 */
export interface AiMark {
  /** 套用的時間 (UTC 毫秒)，閃過之後重新顯示時不再閃。 */
  since: number
  flash: boolean
}

export type AiMarks = (type: Jump['type'], id: string) => AiMark | null

/** 使用者選擇保留或復原後就不再標示。 */
export function aiMarks(messages: Record<string, Message>, setting: Settings['aiMark']): AiMarks {
  const marks = new Map<string, AiMark>()
  if (setting !== 'none') {
    for (const { kind, outcome, time, items } of Object.values(messages)) {
      if (kind !== 'change.applied' || outcome !== null) continue
      for (const { target } of items) {
        if (target) marks.set(`${target.type}:${target.id}`, { since: time, flash: setting === 'flash' })
      }
    }
  }
  return (type, id) => marks.get(`${type}:${id}`) ?? null
}
