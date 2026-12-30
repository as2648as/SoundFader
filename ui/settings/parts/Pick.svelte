<!-- 選一個：三個以下並排，更多用下拉 -->
<script lang="ts" generics="T extends string">
  interface Props {
    label: string
    options: readonly { value: T; label: string; disabled?: boolean }[]
    value: T
    /** 項目來自使用者的資料，不論幾個都用下拉。 */
    list?: boolean
    onchange: (value: T) => void
  }

  let { label, options, value, list = false, onchange }: Props = $props()

  const MOST_BUTTONS = 3
</script>

{#if list || options.length > MOST_BUTTONS}
  <select aria-label={label} {value} onchange={(event) => onchange(event.currentTarget.value as T)}>
    {#each options as option (option.value)}<option value={option.value} disabled={option.disabled}>{option.label}</option>{/each}
  </select>
{:else}
  <span class="buttons" role="group" aria-label={label}>
    {#each options as option (option.value)}
      <button type="button" aria-pressed={option.value === value} disabled={option.disabled} onclick={() => onchange(option.value)}>
        {option.label}
      </button>
    {/each}
  </span>
{/if}

<style>
  select {
    width: var(--set-wide);
    min-height: 32px;
    max-width: 100%;
    color: var(--text);
  }

  .buttons {
    display: flex;
    flex-wrap: wrap;
    border: 1px solid var(--set-line);
    border-radius: 6px;
    overflow: clip;
  }

  button {
    min-height: 30px;
    padding: 4px 12px;
    border: 0;
    border-radius: 0;
    background: none;
    color: var(--dim);

    &:hover:enabled {
      color: var(--text);
    }

    &:focus-visible {
      outline-offset: -2px;
    }

    &[aria-pressed='true'] {
      background: var(--set-line);
      box-shadow: inset 0 -2px var(--live);
      color: var(--text);
    }
  }
</style>
