<script lang="ts">
  import type { GroupView } from '../state/view.ts'
  import OptionSymbol from './base/OptionSymbol.svelte'

  interface Props {
    group: GroupView
    /** 開啟這個選項的清單。 */
    onmenu: (x: number, y: number, option: string) => void
  }

  let { group, onmenu }: Props = $props()

  // `data-optional` 是標題放不下時收起的順序，見 GroupTitle.svelte

  const MENU_GAP = 4
</script>

{#if group.badges.length > 0 || group.titleOptions.length > 0}
  <!-- 裡面都收起來後，外層也不留間距 -->
  <div class="options" data-optional="0">
    {#each group.badges as { id, label, note, symbol, accent } (id)}
      <span class={['badge', { accent }]} role="img" title={note} aria-label={note} data-optional="1">
        <OptionSymbol image={symbol} /><em data-optional={symbol ? 3 : undefined}>{label}</em>
      </span>
    {/each}
    {#each group.titleOptions as { id, label, note, symbol, off } (id)}
      <button
        type="button"
        class={{ off }}
        data-optional="2"
        aria-haspopup="menu"
        aria-label={note}
        title={note}
        onclick={(event) => {
          const box = event.currentTarget.getBoundingClientRect()
          onmenu(box.left, box.bottom + MENU_GAP, id)
        }}
      >
        <OptionSymbol image={symbol} /><em data-optional={symbol ? 3 : undefined}>{label}</em>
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
    background: rgb(120 170 255 / 0.2);
    color: #9cc3ff;
  }

  .accent {
    background: color-mix(in srgb, var(--live) 20%, transparent);
    color: var(--live);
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

  /* 文字收起來後只留圖示 */
  .badge:global([data-trimmed]) {
    justify-content: center;
    width: 22px;
    padding: 0;
  }

  button:global([data-trimmed]) {
    padding: 0 4px;

    .arrow {
      display: none;
    }
  }
</style>
