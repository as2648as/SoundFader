<script lang="ts" generics="T extends string">
  import type { Snippet } from 'svelte'

  interface Props {
    options: { value: T; label: string; disabled?: boolean; note?: string }[]
    value: T
    label: string
    onchange: (value: T) => void
    /** 只顯示圖示；文字改成滑鼠提示。 */
    icon?: Snippet<[T]>
    /** 填滿寬度，每個選項一樣寬。 */
    full?: boolean
  }

  let { options, value, label, onchange, icon, full = false }: Props = $props()
</script>

<div class={['segmented', { icons: icon, full }]} role="group" aria-label={label}>
  {#each options as option (option.value)}
    <button
      type="button"
      aria-pressed={option.value === value}
      disabled={option.disabled}
      title={option.note ?? (icon ? option.label : undefined)}
      aria-label={icon ? option.label : undefined}
      onclick={() => onchange(option.value)}
    >
      {#if icon}{@render icon(option.value)}{:else}{option.label}{/if}
    </button>
  {/each}
</div>

<style>
  .segmented {
    display: inline-flex;
    border: 1px solid var(--line);
    border-radius: 7px;
    overflow: hidden;
  }

  button {
    min-height: var(--segment-height, 30px);
    border: 0;
    border-radius: 0;
    background: none;
    color: var(--dim);
  }

  button[aria-pressed='true'] {
    background: var(--raise);
    color: var(--text);
  }

  .full {
    display: flex;

    button {
      flex: 1;
      padding-inline: 3px;
      white-space: nowrap;
    }
  }

  .icons button {
    display: grid;
    place-items: center;
    width: var(--segment-width, 32px);
    padding: 0;
  }
</style>
