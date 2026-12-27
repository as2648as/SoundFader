<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import { LIST_WIDTH, stepListWidth } from '../layout/outputs.ts'

  interface Props {
    /** 清單實際的寬度。 */
    width: number
    /** 清單在哪一側。 */
    side: 'left' | 'right'
    /** 想要的寬度換成放得下的寬度。 */
    fit: (wanted: number) => number
    /** 拖曳中的寬度；結束時是 null。 */
    onpreview: (width: number | null) => void
    onchange: (width: number) => void
  }

  let { width, side, fit, onpreview, onchange }: Props = $props()

  const KEY_STEP = 10

  let drag = $state.raw<{ x: number; width: number } | null>(null)

  function start(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0) return
    event.currentTarget.setPointerCapture(event.pointerId)
    drag = { x: event.clientX, width }
  }

  function move(event: PointerEvent) {
    if (!drag) return
    const moved = event.clientX - drag.x
    onpreview(fit(drag.width + (side === 'left' ? moved : -moved)))
  }

  function end() {
    if (!drag) return
    const { width: before } = drag
    drag = null
    change(width, before)
    onpreview(null)
  }

  /** 視窗太窄而放不下時，畫面沒有改變就保留原本的設定，視窗放大後才會恢復。 */
  function change(to: number, from: number) {
    if (to !== from) onchange(to)
  }

  function onkeydown(event: KeyboardEvent) {
    const right = { ArrowLeft: -KEY_STEP, ArrowRight: KEY_STEP }[event.key]
    if (!right) return
    event.preventDefault()
    change(fit(stepListWidth(width, side === 'left' ? right : -right)), width)
  }
</script>

<!-- 可以調整的分隔線需要取得焦點，svelte-check 只把它當成一般的分隔線 -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class={['edge', { dragging: drag }]}
  role="separator"
  tabindex="0"
  aria-orientation="vertical"
  aria-valuemin={LIST_WIDTH.icons}
  aria-valuemax={LIST_WIDTH.max}
  aria-valuenow={width}
  title={t('resizeList')}
  aria-label={t('resizeList')}
  onpointerdown={start}
  onpointermove={move}
  onpointerup={end}
  onpointercancel={end}
  onlostpointercapture={end}
  ondblclick={() => onchange(LIST_WIDTH.initial)}
  {onkeydown}
></div>

<style>
  .edge {
    position: relative;
    flex: none;
    width: 1px;
    background: var(--line);
    cursor: col-resize;
    touch-action: none;

    /* 線很細，兩側各多 4px 才好按住 */
    &::after {
      content: '';
      position: absolute;
      inset: 0 -4px;
      z-index: 3;
    }

    &:is(:hover, :focus-visible, .dragging) {
      outline: 0;
      background: var(--live);
      box-shadow: 0 0 0 1px var(--live);
    }
  }
</style>
