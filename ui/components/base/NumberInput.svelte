<script lang="ts">
  import { NumberControl, type NumberSetting } from './number.svelte.ts'

  interface Props extends NumberSetting {
    label: string
    width?: number
  }

  let { label, width = 84, ...setting }: Props = $props()

  const control = new NumberControl(() => setting)
  const { min, max, step } = $derived(setting)

  /** 輸入的數字不必對齊間隔，只到小數一位。 */
  const fit = (typed: number) => Math.round(Math.min(max, Math.max(min, typed)) * 10) / 10
</script>

<input
  type="number"
  aria-label={label}
  value={control.value ?? ''}
  {min}
  {max}
  {step}
  style:width="{width}px"
  onchange={(event) => control.type(event, fit)}
  {@attach control.wheel}
/>

<style>
  input {
    color: var(--text);
    user-select: text;
  }
</style>
