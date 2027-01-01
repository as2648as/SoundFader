import type { Attachment } from 'svelte/attachments'
import type { Meter, Preview, StyleOption } from '../api.ts'

/** 看得出特效差別的狀態；用了 {@link EFFECTS} 時放進 `previews`。 */
export const ALERTS: Preview = {
  key: 'alerts',
  name: { en: 'Muted + overload', 'zh-TW': '靜音與過載', 'zh-CN': '静音与过载', ja: 'ミュートとレベルオーバー' },
  fader: { muted: true },
  master: { sound: 3 },
}

/** 狀態特效的選項，每種樣式共用同樣的三級。不論選哪一級，過載與靜音都要看得出來。 */
export const EFFECTS = {
  id: 'effects',
  name: { en: 'Status effects', 'zh-TW': '狀態特效', 'zh-CN': '状态特效', ja: '状態エフェクト' },
  type: 'choice',
  default: 'full',
  preview: ALERTS.key,
  items: [
    {
      id: 'full',
      name: { en: 'Full', 'zh-TW': '完整', 'zh-CN': '完整', ja: 'フル' },
      note: {
        en: 'Overloaded faders turn red all over, and mute buttons pulse.',
        'zh-TW': '過載時整支泛紅，靜音鈕會明暗變化。',
        'zh-CN': '过载时整支泛红，静音按钮会明暗变化。',
        ja: 'レベルオーバーでフェーダー全体が赤くなり、ミュートボタンが明滅します。',
      },
    },
    {
      id: 'subtle',
      name: { en: 'Subtle', 'zh-TW': '簡約', 'zh-CN': '简约', ja: '控えめ' },
      note: {
        en: 'Overload shows only a red outline and level. No animation.',
        'zh-TW': '過載時只顯示紅框與紅字，沒有動畫。',
        'zh-CN': '过载时只显示红框与红字，没有动画。',
        ja: 'レベルオーバーは赤い枠と数字だけで示し、動きはありません。',
      },
    },
    {
      id: 'off',
      name: { en: 'Off', 'zh-TW': '關', 'zh-CN': '关', ja: 'オフ' },
      note: {
        en: 'Only the meter turns red on overload.',
        'zh-TW': '過載時只有音量表變紅。',
        'zh-CN': '过载时只有电平表变红。',
        ja: 'レベルオーバーでもメーターだけが赤くなります。',
      },
    },
  ],
} satisfies StyleOption

/** 看得出在明暗，但變化不大也不快，才不會一直吸引目光。 */
const BREATHE_MS = 3000
const DIMMEST = 0.7

/** 靜音鈕的明暗。 */
export const breathe = (meter: Meter): Attachment<HTMLElement> =>
  meter.animate((time, element: HTMLElement) => {
    const wave = time === null ? null : (Math.cos(((time % BREATHE_MS) / BREATHE_MS) * 2 * Math.PI) + 1) / 2
    element.style.opacity = wave === null ? '' : (DIMMEST + (1 - DIMMEST) * wave).toFixed(3)
  })

/** 跟著聲音變亮。變化太小時看不出來，不更新。 */
export const glow =
  (meter: Meter): Attachment<HTMLElement> =>
  (element) => {
    let shown = -1
    const stop = meter.watch((level) => {
      const rounded = Math.round(level * 50) / 50
      if (rounded === shown) return
      shown = rounded
      element.style.opacity = String(0.5 + rounded * 0.4)
    })(element)
    return () => {
      stop?.()
      element.style.opacity = ''
    }
  }
