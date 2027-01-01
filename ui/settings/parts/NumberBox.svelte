<!-- 數字：滑桿加數字框；格數太多時滑桿移動一點就差太多，只留數字框 -->
<script lang="ts">
  import { nearest } from '../../layout/arranging.ts'

  interface Props {
    label: string
    /** 不知道目前的數字時沒有，例如依空間調整。 */
    value: number | undefined
    min: number
    max: number
    step?: number
    unit?: string
    /** 拖動滑桿時馬上送出；沒寫時放開才送出。 */
    live?: boolean
    /** 放開才送出時，拖動中的數值。 */
    onpreview?: (value: number) => void
    onchange: (value: number) => void
  }

  let { label, value, min, max, step = 1, unit, live = false, onpreview, onchange }: Props = $props()

  const MOST_STEPS = 1000

  const send = (to: ((value: number) => void) | undefined) => (event: Event & { currentTarget: HTMLInputElement }) => to?.(event.currentTarget.valueAsNumber)

  /** 超出範圍時套用上下限並對齊間隔，看不懂的內容還原成目前的值。 */
  function commit(input: HTMLInputElement) {
    const typed = input.valueAsNumber
    const next = Number.isNaN(typed) ? value : nearest({ min, max, step }, typed)
    input.value = next === undefined ? '' : String(next)
    if (next !== undefined && next !== value) onchange(next)
  }
</script>

{#if (max - min) / step <= MOST_STEPS}
  <!-- 範圍要寫在值前面，否則會先被預設的上限 100 截斷 -->
  <input type="range" aria-label={label} {min} {max} {step} value={value ?? min} oninput={send(live ? onchange : onpreview)} onchange={live ? undefined : send(onchange)} />
{/if}
<span class="box">
  <input type="number" aria-label={label} {min} {max} {step} value={value ?? ''} onchange={(event) => commit(event.currentTarget)} />
  {#if unit}<span>{unit}</span>{/if}
</span>

<style>
  input[type='range'] {
    flex: 0 1 auto;
    width: 160px;
    min-width: 80px;
    min-height: 24px;
    margin: 0;
    padding: 0;
    border: 0;
    background: none;
    accent-color: var(--live);
  }

  .box {
    position: relative;
    flex: none;

    span {
      position: absolute;
      top: 50%;
      right: 9px;
      font-size: 12px;
      pointer-events: none;
      translate: 0 -50%;
    }
  }

  input[type='number'] {
    width: 84px;
    min-height: 32px;
    padding-right: 10px;
    color: var(--text);
    text-align: right;
    appearance: textfield;
    user-select: text;

    &:has(+ span) {
      padding-right: 30px;
    }

    &::-webkit-inner-spin-button {
      display: none;
    }
  }
</style>
