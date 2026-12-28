<script lang="ts">
  import Field from './Field.svelte'

  interface Props {
    label: string
    min: number
    max: number
    step?: number
    value: number
    unit?: string
    onchange: (value: number) => void
  }

  let { label, min, max, step = 1, value, unit = '', onchange }: Props = $props()
</script>

<Field label="{label} {value}{unit}">
  <input type="range" {min} {max} {step} {value} oninput={(event) => onchange(event.currentTarget.valueAsNumber)} />
</Field>

<style>
  input {
    display: block;
    width: 220px;
    min-height: 24px;
    padding: 0;
    border: 0;
    background: none;
    accent-color: var(--live);
  }
</style>
