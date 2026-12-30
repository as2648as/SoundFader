<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { padTextColor, shownFontSize } from '../layout/pads.ts'
  import { timeLeft } from '../state/pad-texts.ts'
  import type { PadView } from '../state/view.ts'
  import AiMark from './AiMark.svelte'
  import { withKeys } from '../shortcuts/keyboard.svelte.ts'
  import { pressing } from './pressing.ts'

  interface Props {
    pad: PadView
    menuOpen: boolean
    /** 按下時就呼叫，不管接上哪一種功能。 */
    onpress: (id: string, pad: HTMLElement) => void
    /** 手放開時就呼叫。 */
    onrelease: (id: string) => void
    /** 編輯版面時按下是選取，不執行功能。 */
    edit?: { selected: boolean; dragging: boolean; limited: boolean; translate?: string; handle: Snippet; onselect: () => void }
  }

  let { pad, menuOpen, onpress, onrelease, edit }: Props = $props()

  const armed = $derived(pad.armed?.length === 0)
  const text = $derived(armed ? t('pressAgain') : pad.text)
  const wait = $derived(edit ? null : pad.wait)
  const second = $derived(armed && !edit ? null : pad.second)
  const textColor = $derived(padTextColor(pad.color, pad.background))
  const pressed = $derived(
    edit ? edit.selected : ({ on: 'true', half: 'mixed', off: 'false', none: undefined } as const)[pad.lamp],
  )
  const hint = $derived(edit ? t('padMoveHint') : wait ? t('stopWaiting') : '')

  let heldId = ''
  const press = pressing({
    down: (element) => {
      heldId = pad.id
      onpress(heldId, element)
      return true
    },
    up: () => onrelease(heldId),
    keeps: () => menuOpen,
  })
  // 按住時不能再操作，例如軟體離線，就當成放開
  const isOperable = $derived(pad.operable && !edit)

  let now = $state(performance.now())
  const left = $derived(wait ? Math.max(0, wait.ends - now) : 0)
  // 時間變成下一秒時才更新
  $effect(() => {
    if (!wait) return
    const { ends } = wait
    let timer: ReturnType<typeof setTimeout>
    const update = () => {
      now = performance.now()
      const rest = ends - now
      if (rest > 0) timer = setTimeout(update, rest % 1000 || 1000)
    }
    update()
    return () => clearTimeout(timer)
  })

  const hasSecond = $derived(second !== null || wait !== null)

  /** 大小與字級照設定；視窗變窄時只縮小顯示的字。 */
  function fitText(button: HTMLElement) {
    const label = button.firstElementChild as HTMLElement
    const configured = pad.fontSize
    // 讀取這些值，文字或樣式改變時才會重新計算
    void [text, pad.bold, pad.italic, pad.w, pad.h, hasSecond]

    const overflows = (size: number) => {
      button.style.fontSize = `${size}px`
      return label.scrollWidth > label.clientWidth + 1 || label.offsetHeight > button.clientHeight - 2
    }
    const fit = () => {
      button.removeAttribute('data-break')
      const size = shownFontSize(configured, overflows)
      button.toggleAttribute('data-break', overflows(size))
    }
    const observer = new ResizeObserver(fit)
    observer.observe(button)
    fit()
    return () => observer.disconnect()
  }
</script>

<button
  type="button"
  class={[
    'pad',
    pad.lamp,
    pad.align,
    { mutes: pad.mutes, armed: armed && !edit, two: hasSecond, waiting: wait, broken: edit && pad.broken },
    edit && ['editing', { selected: edit.selected, dragging: edit.dragging, limited: edit.limited }],
  ]}
  title={[withKeys(pad.text, pad.keys), hint].filter(Boolean).join('\n')}
  aria-pressed={pressed}
  aria-haspopup={pad.opensMenu && !edit ? 'menu' : undefined}
  aria-expanded={pad.opensMenu && !edit ? menuOpen : undefined}
  disabled={!pad.enabled}
  data-pad={pad.id}
  style:--x={pad.x}
  style:--y={pad.y}
  style:--w={pad.w}
  style:--h={pad.h}
  style:font-weight={pad.bold ? 700 : 400}
  style:font-style={pad.italic ? 'italic' : 'normal'}
  style:translate={edit?.translate}
  style:color={textColor}
  style:--custom={pad.background}
  style:--left={wait && left / (wait.seconds * 1000)}
  onclick={edit?.onselect}
  {@attach isOperable && press}
  {@attach fitText}
>
  <span class="text">{text}</span>
  {#if wait}
    <span class="second"><span>{t('waitLeft', { time: timeLeft(left) })}</span></span>
  {:else if second}
    <span class={['second', { dim: second.dim }]}>
      <span>{second.text}</span>
      {#if pad.opensMenu}
        <svg width="8" height="8" viewBox="0 0 8 8" aria-hidden="true"><path d="M1.5 5 4 2.5 6.5 5" /></svg>
      {/if}
    </span>
  {/if}
  {#if pad.aiMark}<AiMark mark={pad.aiMark} />{/if}
  {@render edit?.handle()}
  {#key pad.failures}{#if pad.failures}<span class="flash"></span>{/if}{/key}
</button>

<style>
  .pad {
    position: relative;
    isolation: isolate;
    display: flex;
    grid-row: calc(var(--y) + 1) / span var(--h);
    grid-column: calc(var(--x) + 1) / span var(--w);
    align-items: center;
    justify-content: center;
    min-width: 0;
    min-height: 0;
    padding: 2px 6px;
    background: var(--custom, var(--raise));
    line-height: 1.2;
    text-align: center;
    overflow: hidden;
    touch-action: manipulation;
  }

  .left {
    justify-content: flex-start;
    text-align: left;
  }

  .right {
    justify-content: flex-end;
    text-align: right;
  }

  .two {
    flex-direction: column;
    justify-content: center;
    gap: 1px;
  }

  .text {
    display: block;
    max-width: 100%;
    text-wrap: balance;
  }

  .pad:global([data-break]) .text {
    overflow-wrap: anywhere;
  }

  .second {
    display: flex;
    align-items: center;
    gap: 5px;
    max-width: 100%;
    color: var(--live);
    font-size: 11px;
    font-style: normal;
    font-variant-numeric: tabular-nums;
    font-weight: 400;
    line-height: 1.2;

    span {
      min-width: 0;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    &.dim {
      color: inherit;
      opacity: 0.65;
    }
  }

  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
  }

  /* 燈號要蓋過使用者選的顏色，啟用狀態才看得出來 */
  .pad.on {
    border-color: var(--live);
    background: color-mix(in srgb, var(--live) 38%, #141924);
    color: #fff !important;

    &.mutes {
      border-color: var(--hot);
      background: #7a2437;
    }

    .second {
      color: inherit;
    }
  }

  .pad.half {
    background: color-mix(in srgb, var(--live) 16%, #141924);

    &.mutes {
      background: #3d2130;
    }
  }

  .pad.armed {
    border-color: #d59a35;
    background: #6b4a12;
    color: #fff !important;

    &::after {
      content: '';
      position: absolute;
      inset: auto 0 0;
      height: 3px;
      background: #ffb454;
      transform-origin: left;
      animation: countdown 3s linear forwards;
    }
  }

  /* 沒有動畫時，倒數條會一直是滿的，看不出剩多久 */
  @media (prefers-reduced-motion: reduce) {
    .pad.armed::after {
      display: none;
    }
  }

  .waiting::after {
    content: '';
    position: absolute;
    inset: auto 0 0;
    height: 3px;
    background: var(--live);
    transform: scaleX(var(--left));
    transform-origin: left;
    transition: transform 0.25s linear;
  }

  @media (prefers-reduced-motion: reduce) {
    .waiting::after {
      transition: none;
    }
  }

  .editing {
    cursor: grab;
    touch-action: none;
  }

  .broken {
    border-style: dashed;
    border-color: #ffb454;
  }

  .selected {
    border-color: var(--live);
  }

  /* 調整大小時，已經不能再大或再小 */
  .limited {
    border-color: #ffb454;
  }

  .dragging {
    z-index: 3;
    opacity: 0.85;
    pointer-events: none;
  }

  .flash {
    position: absolute;
    inset: -1px;
    z-index: -1;
    border-radius: inherit;
    background: rgb(255 180 84 / 0.44);
    opacity: 0;
    pointer-events: none;
    animation: flash 0.6s ease-in-out 3;
  }

  @keyframes countdown {
    to {
      transform: scaleX(0);
    }
  }

  @keyframes flash {
    50% {
      opacity: 1;
    }
  }

  @container content (max-width: 640px) {
    .pad {
      padding: 2px 3px;
    }
  }
</style>
