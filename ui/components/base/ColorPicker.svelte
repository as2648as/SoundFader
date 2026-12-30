<script lang="ts">
  interface Props {
    label: string
    /** 自訂顏色的提示文字。 */
    customLabel: string
    colors: readonly string[]
    /** #rrggbb */
    value: string
    onchange: (color: string) => void
  }

  let { label, customLabel, colors, value, onchange }: Props = $props()
</script>

<div class="picker" role="group" aria-label={label}>
  {#each colors as color (color)}
    <button
      type="button"
      aria-label={color}
      aria-pressed={color === value}
      style:background={color}
      onclick={() => onchange(color)}
    ></button>
  {/each}
  <input
    type="color"
    {value}
    title={customLabel}
    aria-label={customLabel}
    oninput={(event) => onchange(event.currentTarget.value)}
  />
</div>

<style>
  .picker {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }

  button {
    width: 28px;
    min-height: 28px;
    padding: 0;
    border-radius: 50%;

    &[aria-pressed='true'] {
      outline: 2px solid var(--text);
      outline-offset: 2px;
    }
  }

  input {
    width: 44px;
    min-height: 28px;
    height: 28px;
    padding: 2px;
  }
</style>
