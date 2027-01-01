<!--
  一支推桿的位置。外觀由樣式插件畫在 .body 裡；這裡負責操作、大小、編輯版面的標示，以及檢查樣式能不能用。
-->
<script lang="ts">
  import { untrack } from 'svelte'
  import { stripSize } from '../../layout/group-size.ts'
  import type { ChannelEvents, ChannelView, FaderLook } from '../../state/view.ts'
  import type { Channel, Mounted, Place } from '../../style-plugins/api.ts'
  import AiMark from '../AiMark.svelte'
  import { useMeters } from '../context.ts'
  import Grip from '../edit/Grip.svelte'
  import { channelOf, isSameChannel, shapeOf } from './channel.ts'
  import { StyleControls, travelOf } from './controls.ts'
  import { formAt, styleWith } from './fallback.ts'
  import { problemOf } from './inspect.ts'
  import { createMeter } from './meter.ts'

  interface Props {
    channel: ChannelView
    look: FaderLook
    events: ChannelEvents
    /** 精簡形式一律是橫向。 */
    horizontal: boolean
    /** `compact` 只有音量；名稱、選單與標示由放它的地方負責，從別處找推桿時也不會找到這一份。 */
    place: Place
    /** 使用者固定的推桿高度。 */
    fixed?: number | null
    /** 使用者固定的直向推桿寬度。 */
    width?: number | null
    /** 同一組有推桿同時顯示圖示與名稱。 */
    twoLines?: boolean
  }

  let {
    channel,
    look,
    events,
    horizontal,
    place,
    fixed = null,
    width = null,
    twoLines = false,
  }: Props = $props()

  const board = useMeters()
  const id = $derived(channel.id)
  const isCompact = $derived(place === 'compact')
  /** 實際用來畫的樣式；選的樣式沒有這種形式時是備用的。 */
  const style = $derived(styleWith(channel.style, isCompact ? 'compact' : 'full'))
  const options = $derived(channel.styleOptions)
  let overload = $state(false)
  let hovered = $state(false)
  let dragging = $state(false)
  /** 行程的長度。 */
  let length = $state(0)

  const shown: Channel = $derived(
    channelOf(channel, { horizontal, place, twoLines, soloButton: look.soloButton, solo: style.solo, overload, hovered, dragging, length }),
  )
  const sizeWhen = (fixed: number | null) =>
    place === 'compact'
      ? styleWith(style, 'compact').compact.size
      : stripSize(styleWith(style, 'full').full.size, shapeOf(channel, { horizontal, place, fixed, titleWidth: 0, soloSpace: look.soloButton }), width)
  const size = $derived(sizeWhen(fixed))
  /** 高度固定的樣式不拉高。 */
  const isRigid = $derived.by(() => {
    const { min, natural } = sizeWhen(null)
    return min[1] === natural[1]
  })

  let body: HTMLElement

  const controls = new StyleControls(() => ({ channel, horizontal, step: look.step, fineStep: look.fineStep, events }), {
    hovered: (on) => (hovered = on),
    dragging: (on) => (dragging = on),
  })

  // 換樣式或換成另一支推桿時才重新建立，其他改變只更新內容
  let mounted: Mounted | null = null
  let last: { channel: Channel; options: ChannelView['styleOptions'] } | null = null
  $effect(() => {
    const [current, target, form] = [style, id, formAt(style, place)]
    const fail = (reason: unknown) => events.styles.failed(current, reason)
    // 樣式的程式會讀取推桿的狀態，不能因此變成這裡的依賴
    untrack(() => {
      const meter = createMeter({ board, id: target, isHorizontal: () => horizontal, onerror: fail })
      last = { channel: shown, options }
      try {
        mounted = form.mount(body, { ...last, controls: controls.attachments, meter }, fail)
      } catch (error) {
        fail(error)
      }
    })
    return () => {
      try {
        mounted?.unmount()
      } catch (error) {
        console.warn(`樣式 ${current.id} 移除時發生錯誤`, error)
      }
      mounted = null
      body.replaceChildren()
    }
  })
  $effect(() => {
    const next = { channel: shown, options }
    const same = last && isSameChannel(last.channel, next.channel) && last.options === options
    untrack(() => {
      if (!same) {
        last = next
        try {
          mounted?.update(next)
        } catch (error) {
          events.styles.failed(style, error)
        }
      }
    })
  })
  // 無障礙資訊還會用到樣式看不到的內容，例如音量上限與語言
  $effect(() => controls.update())

  $effect(() => board.watchOverload(() => [id], (on) => (overload = on)))

  // 排好之後才量得到大小
  $effect(() => {
    void [horizontal, place]
    const current = style
    let last = ''
    let frame = requestAnimationFrame(function check() {
      const { offsetWidth, offsetHeight } = body
      // 看不到時沒有大小，例如收起來的預覽
      if (offsetWidth === 0) return
      const { hasMute, hasSolo } = shown
      const problem = problemOf(controls.placed, body, { horizontal, place, hasMute, hasSolo, width: offsetWidth })
      if (problem === null) return
      // 視窗剛改變大小時，清單、排法與名稱欄要在這之後才跟著改，推桿可能暫時比樣式要求的還小。
      // 下一次更新時大小沒有再改變，才是樣式自己的問題
      const measured = [offsetWidth, offsetHeight, innerWidth, innerHeight].join()
      if (measured === last) return events.styles.failed(current, problem)
      last = measured
      frame = requestAnimationFrame(check)
    })
    return () => cancelAnimationFrame(frame)
  })

  // 樣式可能換掉操作的元素，所以換樣式後要重新量
  $effect(() => {
    void [style, id, place]
    const fader = controls.placed.get('fader')
    if (!fader) return
    const measure = () => {
      if (fader.clientWidth > 0) length = Math.round(travelOf(fader, horizontal).length)
    }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(fader)
    return () => observer.disconnect()
  })

  const isRow = $derived(horizontal && (place === 'single' || place === 'group'))
</script>

<section
  class={[
    'slot',
    {
      horizontal,
      compact: isCompact,
      rigid: isRigid,
      idle: channel.idle,
      pending: channel.pending,
      hidden: channel.hidden,
      editing: events.edit,
      selected: events.edit?.selected === id,
      moving: events.edit?.dragging === id,
      moved: events.move?.id === id,
    },
  ]}
  data-channel={isCompact ? undefined : id}
  data-fader={id}
  data-strip={horizontal ? undefined : ''}
  data-row={isRow ? '' : undefined}
  data-master={!isCompact && channel.isMaster ? '' : undefined}
  data-overload={overload ? '' : undefined}
  data-icon={channel.icon.kind === 'image' ? channel.icon.url : channel.icon.name}
  data-default-icon={channel.iconIsDefault ? '' : undefined}
  aria-label={channel.title}
  style:--channel={channel.color}
  style:--natural-width="{size.natural[0]}px"
  style:--min-width="{size.min[0]}px"
  style:--natural-height="{size.natural[1]}px"
>
  {#if channel.aiMark && !isCompact}<AiMark mark={channel.aiMark} />{/if}
  {#if events.edit && (isRow || !horizontal)}<Grip {channel} edit={events.edit} {horizontal} />{/if}
  <div class="body" bind:this={body}></div>
  {#if style.solo === 'none' && channel.soloed && !isCompact}
    <button type="button" class="solo" {@attach controls.attachments.solo}>S</button>
  {/if}
</section>

<style>
  .slot {
    position: relative;
    isolation: isolate;
    display: flex;
    /* 乘上 100，只有一支時也會縮到放得下；總和小於 1 時 CSS 只縮一部分 */
    flex: 0 calc(100 * (var(--natural-width) - var(--edges, 0px)) / var(--natural-width)) var(--natural-width);
    min-width: var(--min-width);

    &.rigid {
      align-self: flex-end;
    }
  }

  /* 每一列平均分到多出來的高度，最高 76px */
  .horizontal {
    flex: 1 0 auto;
    min-width: 0;
    min-height: var(--row-height, var(--natural-height));

    &.rigid {
      align-self: auto;
    }
  }

  .compact {
    flex: 0 1 var(--natural-width);
    width: var(--natural-width);
    min-width: var(--min-width);
    height: var(--natural-height);
  }

  /* 樣式不支援獨奏時，由這裡標出並可以解除 */
  .solo {
    position: absolute;
    top: 4px;
    right: 4px;
    z-index: 3;
    min-width: 22px;
    min-height: 22px;
    padding: 0;
    border-color: var(--solo);
    background: var(--solo);
    color: #241a02;
    font-size: 12px;
    font-weight: 700;
  }

  .body {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;

    > :global(*) {
      flex: 1 1 auto;
      min-width: 0;
      min-height: 0;
    }
  }

  .idle {
    opacity: 0.6;
  }

  .pending {
    animation: blink 0.5s infinite alternate;
  }

  @keyframes blink {
    to {
      opacity: 0.25;
    }
  }

  /* 輸入數值的框；字型、顏色與對齊沿用樣式的元素 */
  .body :global([data-level-input]) {
    display: block;
    width: 100%;
    min-width: 0;
    max-width: var(--level-width, none);
    min-height: 26px;
    margin-inline: auto;
    padding: 0 2px;
    border-color: transparent;
    background: none;
    line-height: 1.5;
    text-align: inherit;
    field-sizing: content;

    &:read-write {
      cursor: text;

      &:hover {
        border-color: var(--line);
      }
    }

    &:focus {
      border-color: var(--live);
      outline: 0;
      background: var(--groove);
    }
  }

  /* 正在拖到別的輸出 */
  .moved {
    opacity: 0.45;
  }

  /* 以下是編輯版面時的標示 */
  .editing :global([data-title]) {
    cursor: pointer;
    text-decoration: underline dotted #8a97ad;
    text-underline-offset: 4px;
  }

  /* 只有圖示時沒有文字可以畫底線 */
  .editing :global([data-title]:not(:has([data-title-text]))),
  :global([data-icons-only]) .editing :global([data-title]) {
    border-bottom: 1px dotted #8a97ad;
  }

  .selected > .body > :global(*) {
    border-color: var(--channel);
    outline: 1px solid var(--channel);
    outline-offset: -1px;
  }

  .moving {
    opacity: 0.55;

    > .body > :global(*) {
      outline: 2px dashed var(--live);
      outline-offset: -2px;
    }
  }

  .slot.hidden {
    opacity: 0.5;

    &:is(:hover, :focus-within, .selected) {
      opacity: 0.85;
    }
  }
</style>
