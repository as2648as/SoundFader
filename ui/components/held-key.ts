/** 按下就會執行的元素。 */
const PRESSABLE = 'button, [role=button], [role=tab], [role^=menuitem]'

/** 按住 Enter 或空白鍵不算連按，否則會跳過「再按一次確認」。 */
export function ignoreHeldKey(event: KeyboardEvent) {
  if (!event.repeat || (event.key !== 'Enter' && event.key !== ' ')) return
  if (!(event.target instanceof Element && event.target.matches(PRESSABLE))) return
  event.preventDefault()
  event.stopPropagation()
}
