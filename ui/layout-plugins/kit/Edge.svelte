<!-- 可以調整大小的邊線：拖曳、方向鍵與雙擊還原。放不放得下由使用的畫面決定，這裡只量結果 -->
<script lang="ts">
  import { tick } from 'svelte'

  interface Props {
    label: string
    min: number
    max: number
    /** 目前的大小，給輔助工具看的。 */
    value: number
    /** 往哪個方向拖曳會變大。 */
    grows: 'left' | 'right' | 'up'
    /** 邊線移動 1 px 時，大小改變多少。 */
    scale?: number
    /** 畫面上實際的大小；放不下時比想要的小。 */
    measure: () => number
    /** 方向鍵調整後想要的大小，`by` 是增加多少。 */
    step?: (by: number) => number
    /** 還沒存檔的大小；結束時是 null。 */
    onpreview: (wanted: number | null) => void
    onchange: (value: number) => void
    onreset: () => void
  }

  let {
    label,
    min,
    max,
    value,
    grows,
    scale = 1,
    measure,
    step = (by) => measure() + by,
    onpreview,
    onchange,
    onreset,
  }: Props = $props()

  /** 按一次方向鍵，邊線移動多遠。 */
  const KEY_STEP = 10
  const KEYS = {
    left: { ArrowLeft: 1, ArrowRight: -1 },
    right: { ArrowLeft: -1, ArrowRight: 1 },
    up: { ArrowUp: 1, ArrowDown: -1 },
  }

  let drag = $state.raw<{ x: number; y: number; from: number } | null>(null)

  const within = (wanted: number) => Math.round(Math.min(max, Math.max(min, wanted)))

  function start(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0) return
    event.currentTarget.setPointerCapture(event.pointerId)
    drag = { x: event.clientX, y: event.clientY, from: measure() }
  }

  function move(event: PointerEvent) {
    if (!drag) return
    const [dx, dy] = [event.clientX - drag.x, event.clientY - drag.y]
    onpreview(within(drag.from + { left: -dx, right: dx, up: -dy }[grows] * scale))
  }

  async function end() {
    if (!drag) return
    const { from } = drag
    drag = null
    await finish(from)
  }

  /** 視窗放不下時，畫面沒有改變就保留原本的設定，視窗放大後才會恢復。 */
  async function finish(from: number) {
    await tick()
    const to = measure()
    if (to !== from) onchange(to)
    onpreview(null)
  }

  function onkeydown(event: KeyboardEvent) {
    const way = (KEYS[grows] as Record<string, number>)[event.key]
    if (!way) return
    event.preventDefault()
    const from = measure()
    onpreview(within(step(way * Math.max(1, Math.round(KEY_STEP * scale)))))
    void finish(from)
  }
</script>

<!-- 可以調整的分隔線需要取得焦點，svelte-check 只把它當成一般的分隔線 -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class={['edge', { flat: grows === 'up', dragging: drag }]}
  role="separator"
  tabindex="0"
  aria-orientation={grows === 'up' ? 'horizontal' : 'vertical'}
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={value}
  title={label}
  aria-label={label}
  onpointerdown={start}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={end}
  onlostpointercapture={end}
  ondblclick={onreset}
  {onkeydown}
></div>

<style>
  .edge {
    position: relative;
    flex: none;
    width: 1px;
    background: var(--edge-line, var(--line));
    cursor: col-resize;
    touch-action: none;

    /* 線很細，兩側各多 4px 才好按住 */
    &::after {
      content: '';
      position: absolute;
      inset: 0 -4px;
      z-index: 3;
    }

    &.flat {
      width: auto;
      height: 1px;
      cursor: row-resize;

      &::after {
        inset: -4px 0;
      }
    }

    &:is(:hover, :focus-visible, .dragging) {
      outline: 0;
      background: var(--live);
      box-shadow: 0 0 0 1px var(--live);
    }
  }
</style>
