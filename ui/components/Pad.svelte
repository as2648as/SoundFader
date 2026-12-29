<script lang="ts">
  import { onDestroy, type Snippet } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { padTextColor, shownFontSize } from '../layout/pads.ts'
  import type { PadView } from '../state/view.ts'
  import AiMark from './AiMark.svelte'

  interface Props {
    pad: PadView
    menuOpen: boolean
    onpress: () => void
    onrelease: () => void
    onmenu: (anchor: HTMLElement) => void
    /** 編輯版面時按下是選取，不執行動作。 */
    edit?: { selected: boolean; dragging: boolean; limited: boolean; translate?: string; handle: Snippet; onselect: () => void }
  }

  let { pad, menuOpen, onpress, onrelease, onmenu, edit }: Props = $props()

  const text = $derived(pad.armed ? t('pressAgain') : pad.text)
  const option = $derived(pad.current === null ? t('customOption') : pad.options[pad.current])
  const textColor = $derived(padTextColor(pad.color, pad.background))
  const pressed = $derived(
    edit
      ? edit.selected
      : pad.mode === 'tap' || pad.mode === 'multi'
        ? undefined
        : ({ on: 'true', half: 'mixed', off: 'false', none: 'false' } as const)[pad.lamp],
  )

  let holding = false
  // 按住時按鈕可能因為換排法而移除，這時不會收到放開
  onDestroy(letGo)

  function hold() {
    if (holding || !pad.operable) return
    holding = true
    onpress()
  }

  function letGo() {
    if (!holding) return
    holding = false
    onrelease()
  }

  function onclick(event: MouseEvent & { currentTarget: HTMLElement }) {
    if (edit) return edit.onselect()
    if (pad.mode === 'hold' || !pad.operable) return
    if (pad.opensMenu) onmenu(event.currentTarget)
    else onpress()
  }

  function onpointerdown(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (pad.mode !== 'hold' || event.button !== 0 || !pad.operable) return
    // 按住後滑出按鈕再放開，也要收到放開的事件
    event.currentTarget.setPointerCapture(event.pointerId)
    hold()
  }

  function onkeydown(event: KeyboardEvent) {
    if (pad.mode !== 'hold' || !pad.operable || (event.key !== ' ' && event.key !== 'Enter')) return
    event.preventDefault()
    hold()
  }

  /** 大小與字級照設定；視窗變窄時只縮小顯示的字。 */
  function fitText(button: HTMLElement) {
    const label = button.firstElementChild as HTMLElement
    const configured = pad.fontSize
    // 讀取這些值，文字或樣式改變時才會重新計算
    void [text, pad.bold, pad.italic, pad.w, pad.h]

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

<svelte:window onblur={letGo} />

<button
  type="button"
  class={[
    'pad',
    pad.lamp,
    pad.align,
    { mutes: pad.mutes, armed: pad.armed, multi: pad.mode === 'multi', broken: edit && pad.broken },
    edit && ['editing', { selected: edit.selected, dragging: edit.dragging, limited: edit.limited }],
  ]}
  title={edit ? `${pad.text}\n${t('padMoveHint')}` : pad.text}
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
  {onclick}
  {onpointerdown}
  onpointerup={letGo}
  onpointercancel={letGo}
  {onkeydown}
  onkeyup={letGo}
  onblur={letGo}
  {@attach fitText}
>
  <span class="text">{text}</span>
  {#if pad.mode === 'multi'}
    <span class={['option', { custom: pad.current === null }]}>
      <span>{option}</span>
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

  .multi {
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

  .option {
    display: flex;
    align-items: center;
    gap: 5px;
    max-width: 100%;
    color: var(--live);
    font-size: 11px;
    font-style: normal;
    font-weight: 400;
    line-height: 1.2;

    span {
      min-width: 0;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    &.custom {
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
