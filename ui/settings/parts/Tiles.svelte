<!-- 有圖可看的選擇：背景、排法與樣式 -->
<script lang="ts" generics="T extends string">
  import type { Snippet } from 'svelte'

  interface Props {
    label: string
    options: readonly { value: T; label: string; /** 名稱下方的小字。 */ notes?: readonly string[] }[]
    value: string
    picture: Snippet<[T]>
    onchange: (value: T) => void
  }

  let { label, options, value, picture, onchange }: Props = $props()
</script>

<div class="tiles" role="group" aria-label={label}>
  {#each options as option (option.value)}
    <button type="button" aria-label={option.label} aria-pressed={option.value === value} onclick={() => onchange(option.value)}>
      {@render picture(option.value)}
      <span>{option.label}</span>
      {#each option.notes ?? [] as note (note)}<small>{note}</small>{/each}
    </button>
  {/each}
</div>

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(104px, 1fr));
    gap: 8px;
  }

  button {
    display: grid;
    align-content: center;
    justify-items: center;
    gap: 6px;
    min-width: 0;
    padding: 8px 4px 6px;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
    overflow-wrap: anywhere;

    &[aria-pressed='true'] {
      border-color: var(--live);
      box-shadow: inset 0 0 0 1px var(--live);
      color: var(--text);
    }
  }

  small {
    color: var(--dim);
    font-size: 12px;
    line-height: 14px;
  }
</style>
