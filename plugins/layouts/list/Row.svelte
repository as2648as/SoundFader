<!-- 清單的一列：靜音、名稱與音量。音量的樣子由推桿樣式的精簡形式決定 -->
<script lang="ts">
  import { fromAction } from 'svelte/attachments'
  import type { GroupState, Host } from '../../../ui/layout-plugins/view.ts'
  import Grip from '../shared/Grip.svelte'
  import Level from '../shared/Level.svelte'
  import OutputIcon from '../shared/OutputIcon.svelte'
  import { say, TEXTS } from '../shared/texts.ts'

  interface Props {
    host: Host
    group: GroupState
    /** 主畫面正在顯示。 */
    isShown: boolean
    /** 釘選時，它的卡片有沒有浮在旁邊；沒有卡片可以開時不寫。 */
    isFloating?: boolean
    /** 按 Tab 會走到這一列。 */
    isReachable: boolean
    onfocus: () => void
    /** 只看這一個；釘選時浮出它，或閃動主畫面上的。 */
    onselect: () => void
    onstep: (by: -1 | 1) => void
    /** 同時顯示或收起；不能時沒有。 */
    ontoggle?: () => void
  }

  let { host, group, isShown, isFloating, isReachable, onfocus, onselect, onstep, ontoggle }: Props = $props()

  /** Material Design Icons (Apache-2.0) 的 volume-off。 */
  const MUTED =
    'M12,4L9.91,6.09L12,8.18M4.27,3L3,4.27L7.73,9H3V15H7L12,20V13.27L16.25,17.53C15.58,18.04 14.83,18.46 14,18.7V20.77C15.38,20.45 16.63,19.82 17.68,18.96L19.73,21L21,19.73L12,10.73M19,12C19,12.94 18.8,13.82 18.46,14.64L19.97,16.15C20.62,14.91 21,13.5 21,12C21,7.72 18,4.14 14,3.23V5.29C16.89,6.15 19,8.83 19,12M16.5,12C16.5,10.23 15.5,8.71 14,7.97V10.18L16.45,12.63C16.5,12.43 16.5,12.21 16.5,12Z'

  const master = $derived(group.master === null ? undefined : host.faders[group.master])
  const muted = $derived(master?.muted === true)
  const tabindex = $derived(isReachable ? 0 : -1)
  const editing = $derived(host.editing.active)

  function onkeydown(event: KeyboardEvent) {
    const by = ({ ArrowUp: -1, ArrowDown: 1 } as const)[event.key]
    if (!by || event.altKey) return
    event.preventDefault()
    onstep(by)
  }

  /** 音量由主程式畫，出現後才能設定按 Tab 會不會走到。 */
  function reach(element: HTMLElement) {
    const index = tabindex
    const update = () => {
      for (const one of element.querySelectorAll<HTMLElement>('[tabindex]')) if (one.tabIndex !== index) one.tabIndex = index
    }
    update()
    const observer = new MutationObserver(update)
    observer.observe(element, { subtree: true, childList: true, attributes: true, attributeFilter: ['tabindex'] })
    return () => observer.disconnect()
  }
</script>

<!-- 右鍵與拖曳只是捷徑；鍵盤用裡面的按鈕 -->
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div
  class={['row', { shown: isShown, floating: isFloating, offline: group.offline, hidden: group.hidden, editing }]}
  onfocusin={onfocus}
  {@attach fromAction(host.parts.controls, () => ({ id: group.id, kind: 'output' as const }))}
>
  {#if master && master.muted !== null}
    <button type="button" class={['mute', { on: muted }]} {tabindex} {@attach fromAction(host.parts.controls, () => ({ id: master.id, kind: 'mute' as const }))}>
      <OutputIcon icon={muted ? { path: MUTED } : group.icon} />
    </button>
  {:else}
    <span class="mute"><OutputIcon icon={group.icon} /></span>
  {/if}
  <button type="button" class="name" data-name={group.id} {tabindex} aria-pressed={isShown} aria-expanded={isFloating} aria-label={group.name} onclick={onselect} {onkeydown}>
    <!-- 只留圖示時名稱排成兩行，讓「OUT1.MAIN」在句點前換行 -->
    <span class="text">{#each group.shortName.split(/(?=\.)/) as part, index}{#if index > 0}<wbr />{/if}{part}{/each}</span>
    <Level {host} id={group.master} />
  </button>
  {#if ontoggle}
    {const label = $derived(say(isShown ? TEXTS.hide : TEXTS.show, host.language, { name: group.shortName }))}
    <button type="button" class="toggle" {tabindex} title={label} aria-label={label} onclick={ontoggle}>
      <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 6h7{isShown ? '' : 'M6 2.5v7'}" /></svg>
    </button>
  {/if}
  {#if editing && !group.hidden}<span class="grip"><Grip /></span>{/if}
  {#if master}
    <div class="volume" {@attach reach} {@attach fromAction(host.parts.fader, () => ({ id: master.id, place: 'compact' as const }))}></div>
  {/if}
</div>

<style>
  .row {
    position: relative;
    isolation: isolate;
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 38px;
    padding: 4px 6px 5px;
    border-radius: 7px;
    color: var(--dim);
    scroll-margin: 30px;

    &:hover {
      background: rgb(255 255 255 / 0.05);
      color: var(--text);
    }

    &.shown {
      background: var(--raise);
      box-shadow: inset 3px 0 var(--live);
      color: var(--text);
    }

    /* 它的卡片浮在旁邊 */
    &.floating {
      outline: 1px solid var(--live);
      outline-offset: -1px;
      background: rgb(255 255 255 / 0.05);
      color: var(--text);
    }

    &:global([data-overload]) {
      background-color: rgb(255 93 119 / 0.15);
      color: #ff8a9d;

      &.shown {
        box-shadow: inset 3px 0 var(--hot);
      }
    }

    &:has(> .name:focus-visible) {
      outline: 2px solid var(--live);
      outline-offset: -2px;
    }

    &:global([data-dragging]) {
      outline: 2px dashed var(--live);
      outline-offset: -2px;
      opacity: 0.55;
      cursor: grabbing;
    }

    &.offline {
      opacity: 0.55;

      > .volume {
        opacity: 0.5;
      }
    }

    &:not(:has(> .volume)) {
      --beside-volume: 8px;
    }

    /* 「＋」讓開拖曳用的圓點 */
    &.editing:not(.hidden) {
      --beside-grip: 14px;
    }

    &.hidden {
      opacity: 0.5;

      &:is(:hover, :focus-within) {
        opacity: 0.85;
      }
    }
  }

  /* 按鈕鋪滿整列，靜音與音量以外的地方都能切換 */
  .name {
    flex: 1;
    min-width: 0;
    min-height: 0;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: none;
    color: inherit;
    text-align: left;

    &::before {
      content: '';
      position: absolute;
      inset: 0;
      border-radius: 7px;
    }

    &:focus-visible {
      outline: 0;
    }
  }

  .text {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* 沒有外框，28 x 28 都按得到；左右各多 1px，名稱的位置不變 */
  .mute {
    --icon-size: 18px;
    --glow: 255 255 255;

    position: relative;
    z-index: 1;
    display: grid;
    flex: none;
    place-items: center;
    width: 28px;
    height: 28px;
    min-height: 0;
    margin: -1px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: none;
    color: inherit;

    &:focus-visible {
      outline-offset: -2px;
    }

    &:disabled {
      opacity: 1;
      cursor: default;
    }

    &.on {
      --glow: 255 93 119;

      color: var(--hot);
    }

    :global(:is(svg, img)) {
      transition: filter 0.15s;
    }
  }

  /* 指上去有微光，看得出可以按 */
  button.mute:hover:not(:disabled, [aria-disabled='true']) {
    color: #fff;

    &.on {
      color: #ff8a9d;
    }

    :global(:is(svg, img)) {
      filter: drop-shadow(0 0 2px rgb(var(--glow) / 0.4)) drop-shadow(0 0 5px rgb(var(--glow) / 0.3));
    }
  }

  .volume {
    position: relative;
    z-index: 1;
    flex: none;
  }

  .grip {
    flex: none;
  }

  /* 滑鼠指著那一列，或用鍵盤移到時才出現，蓋在名稱尾端，不佔空間 */
  .toggle {
    position: absolute;
    top: 50%;
    right: calc(var(--beside-volume, 40px) + var(--beside-grip, 0px));
    z-index: 2;
    display: grid;
    place-items: center;
    width: 22px;
    height: 22px;
    min-height: 0;
    padding: 0;
    background: #2b364b;
    color: var(--text);
    opacity: 0;
    translate: 0 -50%;

    &:hover {
      border-color: var(--live);
    }

    .row:is(:hover, .floating, :has(:focus-visible)) > & {
      opacity: 1;
    }

    /* 指著音量時，讓出位置顯示數值 */
    .row:has(> .volume:is(:hover, :active, :focus-within)) > & {
      opacity: 0;
      pointer-events: none;
    }

    svg {
      width: 12px;
      height: 12px;
      fill: none;
      stroke: currentColor;
      stroke-width: 1.6;
    }
  }

  /* 放不下時先收起音量，再把名稱縮成圖示下的小字；靜音一定留著 */
  @container list (max-width: 137px) {
    .volume {
      display: none;
    }

    .toggle {
      right: calc(4px + var(--beside-grip, 0px));
    }
  }

  wbr {
    display: none;
  }

  @container list (max-width: 97px) {
    .row {
      flex-direction: column;
      gap: 1px;
      min-height: 46px;
      padding: 2px 3px 5px;
    }

    .mute {
      width: 48px;
      margin: -2px 0 -4px;
    }

    .name {
      flex: none;
      width: 100%;
      text-align: center;
    }

    .text {
      display: -webkit-box;
      -webkit-box-orient: vertical;
      -webkit-line-clamp: 2;
      line-clamp: 2;
      font-size: 10px;
      line-height: 12px;
      white-space: normal;
      overflow-wrap: anywhere;
    }

    wbr {
      display: inline;
    }

    .grip {
      display: none;
    }

    .toggle {
      top: 0;
      right: 0;
      width: 18px;
      height: 18px;
      translate: none;
    }
  }
</style>
