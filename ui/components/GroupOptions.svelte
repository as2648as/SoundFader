<script lang="ts">
  import type { GroupView } from '../state/view.ts'

  interface Props {
    group: GroupView
    onmenu: (x: number, y: number) => void
  }

  let { group, onmenu }: Props = $props()

  const MENU_GAP = 4
</script>

{#if group.badges.length > 0 || group.titleOptions.length > 0}
  <div class="options">
    {#each group.badges as { id, label, note } (id)}<span title={note}>{label}</span>{/each}
    {#each group.titleOptions as { id, name, label } (id)}
      <button
        type="button"
        aria-haspopup="menu"
        title={name}
        onclick={(event) => {
          const box = event.currentTarget.getBoundingClientRect()
          onmenu(box.left, box.bottom + MENU_GAP)
        }}
      >
        {label}
        <svg width="8" height="8" viewBox="0 0 8 8" aria-hidden="true"><path d="M1.5 3 4 5.5 6.5 3" /></svg>
      </button>
    {/each}
  </div>
{/if}

<style>
  .options {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 6px;
    margin: 0 0 8px;
    font-size: 12px;
  }

  span {
    padding: 1px 9px;
    border-radius: 12px;
    background: color-mix(in srgb, var(--live) 20%, transparent);
    color: var(--live);
  }

  button {
    display: flex;
    align-items: center;
    gap: 5px;
    min-height: 24px;
    padding: 1px 9px;
    border-radius: 12px;
    color: var(--dim);
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.4;
  }
</style>
