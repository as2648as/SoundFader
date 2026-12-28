<script lang="ts">
  import { FaderWheel } from '../layout/fader-wheel.ts'
  import { clampDb, dbAt, formatDb, MIN_DB, positionOf, tickBackground } from '../layout/fader.ts'
  import type { ChannelEvents, ChannelView, Effects, FaderLook } from '../state/view.ts'
  import { useMeters } from './context.ts'
  import Meter from './Meter.svelte'
  import { isPanning } from './panning.ts'

  interface Props {
    channel: ChannelView
    look: FaderLook
    effects: Effects
    events: ChannelEvents
    disabled: boolean
    horizontal?: boolean
    /** 放在總覽的卡片內，尺寸較小。 */
    compact?: boolean
  }

  let { channel, look, effects, events, disabled, horizontal = false, compact = false }: Props = $props()

  const PAGE_STEP = 3
  /** 按住 Shift 拖曳時的速度。 */
  const FINE_DRAG = 0.2

  const board = useMeters()
  // 音量改變時 channel 會換成新物件；識別碼沒變就不必重新登記音量表
  const id = $derived(channel.id)
  const level = $derived(channel.db ?? -Infinity)
  const position = $derived(positionOf(level))
  /** 推桿可用的行程；上限到頂時不用變淡。 */
  const reach = $derived(positionOf(channel.maxDb))
  const meterInside = $derived(look.faderStyle !== 'split')
  const split = $derived(look.meterChannels === 'split')
  const lanes = $derived(split ? channel.lanes : [])

  let track: HTMLElement
  let drag: { last: number; position: number; length: number } | null = null

  const set = (db: number) => events.level(id, clampDb(db, channel.maxDb))
  const nudge = (db: number) => set(Math.max(MIN_DB, level) + db)

  function startDrag(event: PointerEvent & { currentTarget: HTMLElement }) {
    if (event.button !== 0 || disabled) return
    drag = {
      last: horizontal ? event.clientX : event.clientY,
      position,
      length: horizontal ? track.clientWidth : track.clientHeight,
    }
    event.currentTarget.setPointerCapture(event.pointerId)
    event.currentTarget.focus({ preventScroll: true })
    event.preventDefault()
    events.hold(id, true)
  }

  function moveDrag(event: PointerEvent) {
    if (!drag) return
    const at = horizontal ? event.clientX : event.clientY
    const moved = ((horizontal ? at - drag.last : drag.last - at) / drag.length) * (event.shiftKey ? FINE_DRAG : 1)
    drag.last = at
    if (moved === 0) return
    drag.position = Math.min(1, Math.max(0, drag.position + moved))
    set(dbAt(drag.position))
  }

  function endDrag() {
    if (!drag) return
    drag = null
    events.hold(id, false)
  }

  function onkeydown(event: KeyboardEvent) {
    if (disabled || event.ctrlKey || event.altKey || event.metaKey) return
    const step = event.shiftKey ? look.fineStep : look.step
    const actions: Record<string, () => void> = {
      ArrowUp: () => nudge(step),
      ArrowRight: () => nudge(step),
      ArrowDown: () => nudge(-step),
      ArrowLeft: () => nudge(-step),
      PageUp: () => nudge(PAGE_STEP),
      PageDown: () => nudge(-PAGE_STEP),
      Home: () => set(MIN_DB),
      End: () => set(channel.maxDb),
      '0': () => set(0),
    }
    const action = actions[event.key]
    if (!action) return
    event.preventDefault()
    action()
  }

  /** 完整特效下，色條跟著聲音變亮。 */
  const glow = (element: HTMLElement) => board.glow(id, meterInside ? 'fader' : 'linear', element)

  const fromWheel = new FaderWheel()

  // 滾輪要能阻止畫面捲動，所以不能用 Svelte 預設的 passive 監聽
  function wheel(element: HTMLElement) {
    const onwheel = (event: WheelEvent) => {
      if (isPanning(event as WheelEvent & { currentTarget: HTMLElement })) return
      event.preventDefault()
      const delta = event.deltaY || event.deltaX
      if (delta === 0 || disabled) return
      const change = (delta < 0 ? 1 : -1) * (event.shiftKey ? look.fineStep : look.step)
      const to = clampDb(fromWheel.next(Math.max(MIN_DB, level), change, event.timeStamp), channel.maxDb)
      // 停在 0 dB、已經到頂或到底時不變，不要重送
      if (change > 0 ? to > level : to < level) events.level(id, to)
    }
    element.addEventListener('wheel', onwheel, { passive: false })
    return () => element.removeEventListener('wheel', onwheel)
  }
</script>

<div
  class={[
    'fader',
    look.faderStyle,
    look.knob,
    { horizontal, compact, master: channel.isMaster, silent: channel.silent },
  ]}
>
  <div
    class="well"
    role="slider"
    tabindex="0"
    aria-label={channel.title}
    aria-orientation={horizontal ? 'horizontal' : 'vertical'}
    aria-valuemin={MIN_DB}
    aria-valuemax={channel.maxDb}
    aria-valuenow={Math.max(MIN_DB, level)}
    aria-valuetext="{formatDb(level)} dB"
    aria-disabled={disabled}
    style:--position={position}
    onpointerdown={startDrag}
    onpointermove={moveDrag}
    onpointerup={endDrag}
    onpointercancel={endDrag}
    onlostpointercapture={endDrag}
    ondblclick={() => !disabled && set(0)}
    {onkeydown}
    {@attach wheel}
  >
    <span class="track" bind:this={track}>
      {#if meterInside}
        <span class="inner-meter"><Meter {id} scale="fader" {lanes} {horizontal} /></span>
      {/if}
      {#if look.ticks}<span class="ticks" style:background={tickBackground(horizontal)}></span>{/if}
      {#if look.faderStyle !== 'meterFirst'}
        <span class="rail"><span class="fill" {@attach effects === 'full' && glow}></span></span>
      {/if}
      {#if reach < 1}<span class="beyond" style:--reach={reach}></span>{/if}
      <span class="zero"></span>
      <span class="cap"></span>
    </span>
  </div>
  {#if !meterInside}
    <span class={['outer-meter', { split }]}><Meter {id} scale="linear" {lanes} {horizontal} /></span>
  {/if}
</div>

<style>
  /*
   * 推桿框 (.well) 與音量表是兩個獨立元件。
   * 行程 (.track) 上下內縮 --inset，推桿帽推到底也不會碰到框，各推桿的 0 dB 也會對齊。
   */
  .fader {
    --inset: 20px;
    --well: 48px;
    --cap: 36px;
    --rail: 4px;
    --meter: 9px;

    display: flex;
    justify-content: center;
    gap: 12px;
    width: 100%;
    height: 100%;
  }

  .master {
    --well: 62px;
    --cap: 48px;
    --rail: 8px;
    --meter: 15px;
  }

  .compact {
    --inset: 19px;
    --well: 40px;
    --cap: 30px;
    --meter: 8px;

    gap: 10px;
  }

  .compact.master {
    --well: 50px;
    --cap: 38px;
    --meter: 12px;
  }

  .meterInside {
    --inset: 14px;
    --well: 62px;
    --cap: 48px;
    --meter: 16px;
    --offset: 4px;

    &.master {
      --well: 84px;
      --cap: 66px;
      --meter: 26px;
      --rail: 6px;
      --offset: 5px;
    }

    &.compact {
      --well: 54px;
      --cap: 42px;
      --meter: 14px;
    }

    &.compact.master {
      --well: 68px;
      --cap: 54px;
      --meter: 20px;
    }
  }

  .meterFirst {
    --inset: 12px;
    --well: 58px;
    --cap: 50px;
    --cap-length: 8px;
    --meter: 30px;

    &.master {
      --well: 80px;
      --cap: 72px;
      --cap-length: 10px;
      --meter: 46px;
    }

    &.compact {
      --well: 50px;
      --cap: 42px;
      --meter: 26px;
    }

    &.compact.master {
      --well: 64px;
      --cap: 56px;
      --meter: 36px;
    }
  }

  .well {
    position: relative;
    flex: none;
    width: var(--well);
    border: 1px solid var(--line);
    border-radius: 8px;
    background: rgb(6 9 15 / 0.38);
    /* 維持一般箭頭游標，改以推桿帽變亮表示可以拖曳 */
    cursor: default;
    touch-action: none;

    &:hover {
      border-color: rgb(150 172 214 / 0.42);
    }

    &:active {
      border-color: rgb(150 172 214 / 0.7);
    }

    &:is(:hover, :active, :focus-visible) .cap {
      filter: brightness(1.3);
    }
  }

  .track {
    position: absolute;
    inset: var(--inset) 0;
  }

  .inner-meter {
    position: absolute;
    inset-block: 0;
    left: calc(50% - var(--meter) / 2 + var(--offset, 0px));
    width: var(--meter);
    border-radius: 3px;
  }

  .outer-meter {
    flex: none;
    width: var(--meter);
    border-radius: 4px;

    &.split {
      width: calc(var(--meter) + 3px);
    }
  }

  .rail {
    position: absolute;
    inset-block: 0;
    left: calc(50% - var(--rail) / 2);
    width: var(--rail);
    border-radius: 4px;
    background: var(--groove);
  }

  .meterInside .rail {
    left: calc(50% - var(--meter) / 2 + var(--offset) - var(--rail) - 3px);
  }

  .fill {
    position: absolute;
    inset: calc((1 - var(--position)) * 100%) 0 0;
    border-radius: 4px;
    background: var(--channel);
    opacity: 0.7;
  }

  /* 刻度與 0 dB 線只畫在推桿兩側 */
  .ticks,
  .zero {
    --side: 6px;

    position: absolute;
    mask-image: linear-gradient(90deg, #000 var(--side), transparent 0 calc(100% - var(--side)), #000 0);
  }

  .ticks {
    inset: 0 4px;
  }

  .zero {
    inset-inline: 4px;
    top: 25%;
    height: 1px;
    background: rgb(190 205 235 / 0.55);
  }

  /* 推桿到不了的行程；蓋住它而不是改透明度，音量表才不必每次重畫 */
  .beyond {
    position: absolute;
    inset: calc(var(--inset) * -1) 0 calc(var(--reach) * 100%);
    border-radius: 7px 7px 0 0;
    background: rgb(15 20 30 / 0.72);
  }

  .cap {
    position: absolute;
    left: 50%;
    top: calc((1 - var(--position)) * 100%);
    width: var(--cap);
    translate: -50% -50%;
  }

  .silent {
    opacity: 0.4;
    filter: saturate(0.2);
  }

  /* 推桿帽造型。只改外觀，拖曳範圍是整個外框，所以變薄不影響操作 */
  .cap {
    --direction: 0deg;

    outline: 1px solid rgb(6 9 15 / 0.75);
  }

  .horizontal .cap {
    --direction: 90deg;
  }

  .glass:not(.meterFirst) {
    .cap {
      height: 10px;
      border-radius: 5px;
      background:
        linear-gradient(
          var(--direction),
          transparent calc(50% - 1px),
          var(--channel) 0 calc(50% + 1px),
          transparent 0
        ),
        rgb(222 233 255 / 0.24);
      box-shadow: inset 0 0 0 1px rgb(222 233 255 / 0.5);
    }

    &.master .cap {
      height: 12px;
      border-radius: 6px;
    }

    .well:is(:hover, :active) .cap {
      background:
        linear-gradient(
          var(--direction),
          transparent calc(50% - 1px),
          var(--channel) 0 calc(50% + 1px),
          transparent 0
        ),
        rgb(222 233 255 / 0.5);
    }

    &.horizontal .cap {
      width: 8px;
      height: var(--cap);
      border-radius: 4px;
    }
  }

  .line:not(.meterFirst) {
    .cap {
      height: 4px;
      border-radius: 2px;
      outline-width: 2px;
      background: var(--channel);
    }

    &.master .cap {
      height: 5px;
    }

    &.horizontal .cap {
      width: 4px;
      height: var(--cap);
    }
  }

  .arrows:not(.meterFirst) {
    .cap {
      height: 12px;
      outline: 0;
      background: linear-gradient(
        var(--direction),
        transparent calc(50% - 0.5px),
        rgb(235 242 255 / 0.75) 0 calc(50% + 0.5px),
        transparent 0
      );

      &::before,
      &::after {
        content: '';
        position: absolute;
        inset: 0 auto 0 0;
        width: 9px;
        background: var(--channel);
        clip-path: polygon(0 0, 100% 50%, 0 100%);
      }

      &::after {
        inset: 0 0 0 auto;
        clip-path: polygon(100% 0, 0 50%, 100% 100%);
      }
    }

    &.horizontal .cap {
      width: 10px;
      height: var(--cap);

      &::before {
        inset: 0 0 auto;
        width: auto;
        height: 6px;
        clip-path: polygon(0 0, 100% 0, 50% 100%);
      }

      &::after {
        inset: auto 0 0;
        width: auto;
        height: 6px;
        clip-path: polygon(50% 0, 100% 100%, 0 100%);
      }
    }
  }

  .meterFirst .cap {
    height: var(--cap-length);
    border: 1px solid var(--groove);
    border-radius: 3px;
    outline: 0;
    background: linear-gradient(var(--groove) 0 20%, var(--channel) 20% 80%, var(--groove) 80%);
  }

  .meterFirst.horizontal .cap {
    background: linear-gradient(90deg, var(--groove) 0 20%, var(--channel) 20% 80%, var(--groove) 80%);
  }

  /* 橫向：推桿在上、音量表在下 */
  .horizontal {
    --well: 26px;
    --cap: 18px;
    --cap-length: 14px;
    --meter: 5px;

    display: grid;
    justify-content: stretch;
    gap: 4px;
    height: auto;

    &.master {
      --well: 32px;
      --cap: 24px;
      --cap-length: 18px;
      --rail: 8px;
      --meter: 8px;
    }

    &.meterInside {
      --well: 32px;
      --cap: 22px;
      --rail: 3px;
      --meter: 8px;
      --offset: 3px;
    }

    &.meterInside.master {
      --well: 40px;
      --cap: 28px;
      --rail: 4px;
      --meter: 12px;
    }

    &.meterFirst {
      --well: 32px;
      --cap: 26px;
      --cap-length: 7px;
      --meter: 16px;
    }

    &.meterFirst.master {
      --well: 40px;
      --cap: 32px;
      --cap-length: 9px;
      --meter: 22px;
    }

    .well {
      width: auto;
      height: var(--well);
    }

    .track {
      inset: 0 calc(var(--cap-length) / 2 + 5px);
    }

    .inner-meter {
      inset: calc(50% - var(--meter) / 2 + var(--offset, 0px)) 0 auto;
      width: auto;
      height: var(--meter);
    }

    .outer-meter {
      display: block;
      width: auto;
      height: var(--meter);
      border-radius: 3px;

      &.split {
        height: calc(var(--meter) + 3px);
      }
    }

    .rail {
      inset: calc(50% - var(--rail) / 2) 0 auto;
      width: auto;
      height: var(--rail);
    }

    &.meterInside .rail {
      top: calc(50% - var(--meter) / 2 + var(--offset) - var(--rail) - 2px);
      left: 0;
    }

    .fill {
      inset: 0 calc((1 - var(--position)) * 100%) 0 0;
    }

    .ticks,
    .zero {
      --side: 4px;

      mask-image: linear-gradient(#000 var(--side), transparent 0 calc(100% - var(--side)), #000 0);
    }

    .ticks {
      inset: 3px 0;
    }

    .zero {
      inset: 3px auto 3px 75%;
      width: 1px;
      height: auto;
    }

    .beyond {
      inset: 0 calc((var(--cap-length) / 2 + 5px) * -1) 0 calc(var(--reach) * 100%);
      border-radius: 0 7px 7px 0;
    }

    .cap {
      top: 50%;
      left: calc(var(--position) * 100%);
      width: var(--cap-length);
      height: var(--cap);
    }
  }

  /* 直向推桿跟著 ChannelStrip 的寬度縮小 */
  @container strip (max-width: 90px) {
    .fader.master:not(.horizontal) {
      --well: 46px;
      --cap: 36px;
      --rail: 6px;
      --meter: 11px;

      gap: 9px;

      &.meterInside {
        --well: 64px;
        --cap: 52px;
        --meter: 20px;
      }

      &.meterFirst {
        --well: 60px;
        --cap: 52px;
        --meter: 36px;
      }
    }
  }

  @container strip (max-width: 68px) {
    .fader.master:not(.horizontal) {
      --well: 38px;
      --cap: 30px;
      --meter: 10px;

      &.meterInside {
        --well: 56px;
        --cap: 44px;
        --meter: 16px;
      }

      &.meterFirst {
        --well: 54px;
        --cap: 46px;
        --meter: 30px;
      }
    }
  }

  @container strip (max-width: 62px) {
    .fader:not(.master, .horizontal) {
      --well: 29px;
      --cap: 23px;
      --meter: 7px;

      gap: 8px;

      &.meterInside {
        --well: 44px;
        --cap: 34px;
        --meter: 11px;
      }

      &.meterFirst {
        --well: 42px;
        --cap: 36px;
        --meter: 20px;
      }
    }
  }

  @container strip (max-width: 46px) {
    .fader:not(.master, .horizontal):is(.meterInside, .meterFirst) {
      --well: 38px;
      --cap: 30px;
    }
  }

  :global([data-effects='full']) .cap {
    box-shadow: 0 1px 3px rgb(0 0 0 / 0.47);
  }

  :global([data-effects='full']) .glass:not(.meterFirst) .cap {
    box-shadow: inset 0 0 0 1px rgb(222 233 255 / 0.5);
  }

  :global([data-effects='full']) :is(.line, .arrows):not(.meterFirst) .cap {
    box-shadow: none;
  }
</style>
