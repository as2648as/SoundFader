<script lang="ts">
  import { untrack } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { sectionsOf } from '../layout/outputs.ts'
  import type { GroupView, OutputEvents } from '../state/view.ts'
  import { useMeters } from './context.ts'
  import { channelIds, outputTitle } from './output.ts'
  import OutputLabel from './OutputLabel.svelte'
  import OutputList from './OutputList.svelte'
  import { onWheel } from './wheel.ts'

  interface Props {
    groups: GroupView[]
    selected: string
    events: OutputEvents
    /** 展開全部輸出。 */
    open: boolean
    onopen: (open: boolean) => void
  }

  let { groups, selected, events, open, onopen }: Props = $props()

  /** 滾一下會送出好幾次事件，間隔太短的不算，避免一次跳過好幾個輸出。 */
  const WHEEL_INTERVAL_MS = 90

  const board = useMeters()
  const sections = $derived(sectionsOf(groups))
  /** 和展開的清單同樣順序。 */
  const outputs = $derived(sections.flatMap((section) => section.outputs))
  const index = $derived(outputs.findIndex((group) => group.id === selected))
  const group = $derived(outputs[index])
  const title = $derived(outputTitle(group))

  const list: OutputEvents = $derived({
    select: (id) => {
      events.select(id)
      if (open) onopen(false)
    },
    menu: (id, x, y) => events.menu(id, x, y),
    move: events.move,
    edit: events.edit,
  })

  /** 拖著推桿指到選擇列才展開的清單，放下或取消後收回。 */
  let isBorrowed = false
  function borrow() {
    isBorrowed = true
    onopen(true)
  }
  $effect(() => {
    if (events.move.id !== null || !isBorrowed) return
    isBorrowed = false
    untrack(() => onopen(false))
  })

  const step = (by: number) => list.select(outputs[(index + by + outputs.length) % outputs.length].id)

  let wheelAt = -Infinity
  const wheel = onWheel((delta, { timeStamp }) => {
    if (timeStamp - wheelAt < WHEEL_INTERVAL_MS) return
    wheelAt = timeStamp
    step(delta < 0 ? -1 : 1)
  })

  function focusSelected(popup: HTMLElement) {
    const selected = popup.querySelector<HTMLElement>('[aria-selected=true]')
    selected?.focus({ preventScroll: true })
    // 能放下的通常在目前的輸出附近
    if (isBorrowed) selected?.scrollIntoView({ block: 'center' })
  }
</script>

{#snippet arrow(by: number, label: string, path: string)}
  <button type="button" class="arrow" title={label} aria-label={label} disabled={outputs.length < 2} onclick={() => step(by)}>
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={path} /></svg>
  </button>
{/snippet}

<div class="picker" data-tour="outputs" {@attach wheel}>
  {@render arrow(-1, t('previousOutput'), 'M10 3.5 5.5 8l4.5 4.5')}
  <button
    type="button"
    class={['current', { offline: !group.online || group.absent, hidden: group.hidden }]}
    data-output={group.id}
    data-opens="outputs"
    aria-expanded={open}
    {title}
    aria-label="{t('chooseOutput')}: {title}"
    onclick={() => onopen(!open)}
    {@attach (element) => board.overload(() => channelIds(group), element)}
    {@attach (element) => events.move.target(element, () => group.id, open ? undefined : borrow)}
  >
    <OutputLabel {group} shape="current" note={sections.length > 1 ? group.source.name : undefined} />
    <span
      class="dot"
      title={t('otherOverload')}
      {@attach (dot) => board.overload(() => channelIds(...outputs.filter(({ id }) => id !== selected)), dot)}
    ></span>
    <span class="count">{index + 1} / {outputs.length}</span>
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="M4 6l4 4 4-4" /></svg>
  </button>
  {@render arrow(1, t('nextOutput'), 'M6 3.5 10.5 8 6 12.5')}
  {#if open}
    <div class="popup scroll" data-popup {@attach focusSelected}>
      <OutputList {groups} {selected} shape="option" events={list} />
    </div>
  {/if}
</div>

<style>
  .picker {
    --height: 45px;

    display: flex;
    flex: none;
    height: var(--height);
    border-bottom: 1px solid var(--line);
    background: var(--panel);
  }

  .arrow,
  .current {
    border: 0;
    border-radius: 0;
    background: none;

    &:hover {
      background: rgb(255 255 255 / 0.05);
      color: var(--text);
    }

    &:focus-visible {
      outline-offset: -2px;
    }
  }

  .arrow {
    display: grid;
    flex: none;
    place-items: center;
    width: 40px;
    padding: 0;
    color: var(--dim);
  }

  .current {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 10px;
    min-width: 0;
    padding: 4px 10px;
    border-inline: 1px solid var(--line);
    text-align: left;

    &[aria-expanded='true'] > svg {
      rotate: 180deg;
    }

    &.offline > :global(.label) {
      opacity: 0.55;
    }

    &.hidden:not(:hover, :focus-visible) > :global(.label) {
      opacity: 0.5;
    }
  }

  svg {
    flex: none;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }

  .dot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--hot);

    &:not(:global([data-overload])) {
      display: none;
    }
  }

  .count {
    flex: none;
    color: var(--dim);
    font-size: 12px;
  }

  /* 蓋在內容區上，留在標題列與狀態列之間 */
  .popup {
    position: absolute;
    inset: var(--height) 8px auto;
    z-index: 13;
    max-height: calc(100% - var(--height) - 8px);
    padding: 6px;
    border: 1px solid var(--popup-line);
    border-radius: 0 0 10px 10px;
    background: var(--popup);
    box-shadow: 0 14px 36px rgb(0 0 0 / 0.73);
    overflow: hidden auto;
  }

  @container panel (max-width: 520px) {
    .count {
      display: none;
    }
  }
</style>
