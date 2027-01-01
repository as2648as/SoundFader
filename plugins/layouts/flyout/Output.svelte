<!-- 一個輸出：標題、總輸出，以及正在播放的程式。箭頭只收起程式，總輸出一直都在 -->
<script lang="ts">
  import { fromAction } from 'svelte/attachments'
  import type { FaderState, GroupState, Host } from '../../../ui/layout-plugins/view.ts'
  import OutputIcon from '../shared/OutputIcon.svelte'
  import { say, TEXTS } from '../shared/texts.ts'
  import type { mainChoices } from './shown.ts'

  interface Props {
    host: Host
    group: GroupState
    playing: readonly FaderState[]
    /** 是主要輸出，而且可以換成別的時才有。 */
    choices: ReturnType<typeof mainChoices>
    isFolded: boolean
    onfold: () => void
  }

  let { host, group, playing, choices, isFolded, onfold }: Props = $props()

  const canFold = $derived(playing.length > 0)
  const folded = $derived(canFold && isFolded)
  const shown = $derived([...(group.master === null ? [] : [group.master]), ...(folded ? [] : playing.map(({ id }) => id))])
  const foldLabel = $derived(
    folded
      ? `${say(TEXTS.unfold, host.language)} (${say(TEXTS.foldedCount, host.language, { count: playing.length })})`
      : say(TEXTS.fold, host.language),
  )

  /** 正在選主要輸出。 */
  let isChoosing = $state(false)
  const isListed = $derived(isChoosing && choices !== null)
  let title: HTMLElement | undefined = $state()

  function choose(item: string) {
    isChoosing = false
    title?.focus({ preventScroll: true })
    host.run({ type: 'set', until: 'stay', items: [{ option: choices!.option.id, item }] })
  }

  /** 開啟後移到目前的那一項。 */
  function focusCurrent(list: HTMLElement) {
    const current = list.querySelector<HTMLElement>('[aria-checked=true]') ?? list.querySelector('button')
    current?.focus({ preventScroll: true })
    list.scrollIntoView({ block: 'nearest' })
    current?.scrollIntoView({ block: 'nearest' })
  }

  function onlistkey(event: KeyboardEvent) {
    const list = event.currentTarget as HTMLElement
    if (event.key === 'Escape') {
      isChoosing = false
      title?.focus({ preventScroll: true })
    } else {
      const by = ({ ArrowUp: -1, ArrowDown: 1 } as const)[event.key]
      if (!by) return
      const buttons = [...list.querySelectorAll('button')]
      buttons[(buttons.indexOf(event.target as HTMLButtonElement) + by + buttons.length) % buttons.length].focus()
    }
    event.preventDefault()
  }

  /** 標題的右鍵選單；用鍵盤開啟時沒有滑鼠位置。 */
  function oncontextmenu(event: MouseEvent) {
    event.preventDefault()
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect()
    host.openMenu(group.id, event.clientX || box.left + 20, event.clientY || box.bottom)
  }
</script>

{#snippet name()}
  <OutputIcon icon={group.icon} />
  <span class="text">{group.name}</span>
{/snippet}

<section class={{ offline: group.offline }} aria-label={group.name} data-group={group.id} {@attach fromAction(host.parts.drop, () => ({ id: group.id }))}>
  <!-- 裡面的按鈕用鍵盤也能開啟同一個選單 -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div class="title" {oncontextmenu}>
    {#if canFold}
      <button
        type="button"
        class={['fold', { over: folded && playing.some(({ overload }) => overload) }]}
        aria-expanded={!folded}
        title={foldLabel}
        aria-label="{group.name}：{foldLabel}"
        onclick={onfold}
      >
        <svg viewBox="0 0 12 12" aria-hidden="true"><path d="M4 2.5 8 6l-4 3.5" /></svg>
        {#if folded}{playing.length}{/if}
      </button>
    {/if}
    {#if choices}
      {const label = $derived(`${choices.option.name}：${group.name}`)}
      <button
        type="button"
        class="name"
        aria-haspopup="menu"
        aria-expanded={isListed}
        title={label}
        aria-label={label}
        disabled={choices.option.disabled}
        bind:this={title}
        onclick={() => (isChoosing = !isChoosing)}
      >
        {@render name()}
        <svg class="more" viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 4.5 6 8l3.5-3.5" /></svg>
      </button>
    {:else}
      <div class="name" title={group.name}>{@render name()}</div>
    {/if}
    {#if folded && playing.some(({ soloed }) => soloed)}<b>S</b>{/if}
  </div>
  {#if isListed && choices}
    <div class="choices" role="menu" tabindex="-1" aria-label={choices.option.name} onkeydown={onlistkey} {@attach focusCurrent}>
      {#each choices.items as { id, name } (id)}
        <button type="button" role="menuitemradio" aria-checked={id === choices.option.value} title={name} onclick={() => choose(id)}>
          <i></i><span class="text">{name}</span>
        </button>
      {/each}
    </div>
  {/if}
  <div class="faders">
    {#each shown as id (id)}
      <div {@attach fromAction(host.parts.fader, () => ({ id, direction: 'horizontal' as const }))}></div>
    {/each}
  </div>
</section>

<style>
  section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 6px;
    border-radius: 6px;

    & + :global(&) {
      margin-top: 10px;
      padding-top: 10px;
      border-top: 1px solid var(--line);
      border-top-left-radius: 0;
      border-top-right-radius: 0;
    }
  }

  /* 和主畫面的其他排法相同 */
  .offline > * {
    opacity: 0.45;
  }

  .title {
    display: flex;
    align-items: center;
    gap: 4px;
    min-width: 0;
  }

  svg {
    flex: none;
    width: 12px;
    height: 12px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.6;
  }

  /* 寬度固定，收起幾支的數字出現時其他東西不會移動 */
  .fold {
    display: flex;
    flex: none;
    align-items: center;
    gap: 3px;
    width: 38px;
    padding: 0 3px 0 8px;
    border: 0;
    background: none;
    color: var(--dim);
    font-size: 12px;
    font-weight: 600;

    &:is(:hover, :focus-visible) {
      background: var(--raise);
      color: var(--text);
    }

    &[aria-expanded='true'] > svg {
      rotate: 90deg;
    }

    &.over {
      color: var(--hot);
    }
  }

  .name {
    display: flex;
    flex: 1;
    align-items: center;
    gap: 8px;
    min-width: 0;
    min-height: 34px;
    padding: 3px 8px;
    text-align: left;
  }

  /* 不能選的沒有外框，仍留位置，圖示才會和可以選的對齊 */
  div.name {
    border: 1px solid transparent;
  }

  .more {
    transition: rotate 0.15s;

    [aria-expanded='true'] > & {
      rotate: 180deg;
    }
  }

  .text {
    flex: 1;
    min-width: 0;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  b {
    flex: none;
    padding: 0 5px;
    border-radius: 4px;
    background: var(--solo);
    color: #241a02;
    font: 700 11px/16px sans-serif;
  }

  .choices {
    display: grid;
    gap: 2px;
    padding: 4px;
    border: 1px solid var(--popup-line);
    border-radius: 8px;
    background: var(--popup);

    > button {
      display: flex;
      align-items: center;
      gap: 8px;
      min-height: 32px;
      padding: 3px 8px;
      border: 0;
      background: none;
      text-align: left;

      &:is(:hover, :focus-visible) {
        background: var(--popup-hover);
      }

      > .text {
        font-weight: 400;
      }
    }

    i {
      flex: none;
      width: 12px;
      height: 12px;
      border: 1px solid #8a97ad;
      border-radius: 50%;
    }

    [aria-checked='true'] > i {
      border: 4px solid var(--live);
    }
  }
</style>
