<script lang="ts">
  import Field from './Field.svelte'

  interface Props {
    label: string
    min: number
    max: number
    value: number
    unit: string
    onchange: (value: number) => void
  }

  let { label, min, max, value, unit, onchange }: Props = $props()

  /** 超過範圍時套用上下限；看不懂的內容還原成目前的值。 */
  function commit(input: HTMLInputElement) {
    const typed = input.valueAsNumber
    const next = Number.isNaN(typed) ? value : Math.round(Math.min(max, Math.max(min, typed)) * 10) / 10
    input.value = String(next)
    if (next !== value) onchange(next)
  }
</script>

<Field {label}>
  <input type="number" {min} {max} step="0.1" {value} onchange={(event) => commit(event.currentTarget)} />
  {unit}
</Field>

<style>
  input {
    width: 72px;
    color: var(--text);
  }
</style>
