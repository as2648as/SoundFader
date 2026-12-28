<script lang="ts">
  interface Props {
    label: string
    value: number
    min: number
    max: number
    step: number
    width?: number
    onchange: (value: number) => void
  }

  let { label, value, min, max, step, width = 84, onchange }: Props = $props()

  /** 超出範圍時套用上下限，看不懂的內容還原成目前的值。 */
  function commit(input: HTMLInputElement) {
    const typed = input.valueAsNumber
    const next = Number.isNaN(typed) ? value : Math.round(Math.min(max, Math.max(min, typed)) * 10) / 10
    input.value = String(next)
    if (next !== value) onchange(next)
  }
</script>

<input
  type="number"
  aria-label={label}
  {value}
  {min}
  {max}
  {step}
  style:width="{width}px"
  onchange={(event) => commit(event.currentTarget)}
/>

<style>
  input {
    color: var(--text);
    user-select: text;
  }
</style>
