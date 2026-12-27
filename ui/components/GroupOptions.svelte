<script lang="ts">
  import type { GroupView } from '../state/view.ts'
  import OptionSymbol from './base/OptionSymbol.svelte'

  interface Props {
    group: GroupView
    onmenu: (x: number, y: number) => void
  }

  let { group, onmenu }: Props = $props()

  const MENU_GAP = 4
</script>

{#if group.badges.length > 0 || group.titleOptions.length > 0}
  <div class="options">
    {#each group.badges as { id, label, note, symbol } (id)}
      <span class={['badge', { call: symbol === 'phone' }]} role="img" title={note} aria-label={note}>
        <OptionSymbol name={symbol} /><em>{label}</em>
      </span>
    {/each}
    {#each group.titleOptions as { id, label, note, symbol, off } (id)}
      <button
        type="button"
        class={{ off }}
        aria-haspopup="menu"
        aria-label={note}
        title={note}
        onclick={(event) => {
          const box = event.currentTarget.getBoundingClientRect()
          onmenu(box.left, box.bottom + MENU_GAP)
        }}
      >
        <OptionSymbol name={symbol} /><em>{label}</em>
        <svg class="arrow" width="8" height="8" viewBox="0 0 8 8" aria-hidden="true"><path d="M1.5 3 4 5.5 6.5 3" /></svg>
      </button>
    {/each}
  </div>
{/if}

<style>
  .options {
    display: flex;
    flex: none;
    align-items: center;
    justify-content: center;
    gap: 4px;
    min-width: 0;
    margin: var(--options-margin, 0 0 8px);
    font-size: 12px;
  }

  em {
    font-style: normal;
    white-space: nowrap;
  }

  .badge {
    display: flex;
    align-items: center;
    gap: 4px;
    height: 22px;
    padding: 0 7px;
    border-radius: 11px;
    background: color-mix(in srgb, var(--live) 20%, transparent);
    color: var(--live);
  }

  .call {
    background: rgb(120 170 255 / 0.2);
    color: #9cc3ff;
  }

  button {
    display: flex;
    align-items: center;
    gap: 5px;
    height: 22px;
    min-height: 22px;
    padding: 0 8px;
    border-radius: 12px;
  }

  .off {
    border-color: transparent;
    background: none;
    color: var(--dim);

    &:hover {
      background: rgb(255 255 255 / 0.08);
    }
  }

  .arrow {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
  }

  /* 空間不夠時只留圖示；沒有圖示的仍要留文字 */
  @container card (max-width: 430px) {
    .badge:has(:global(.symbol)) {
      justify-content: center;
      width: 22px;
      padding: 0;
    }

    :is(.badge, .off) :global(.symbol + em) {
      display: none;
    }
  }

  @container card (max-width: 290px) {
    button :global(.symbol + em) {
      display: none;
    }
  }

  @container card (max-width: 190px) {
    button {
      padding: 0 4px;
    }

    .arrow {
      display: none;
    }
  }
</style>
