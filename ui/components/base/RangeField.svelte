<script lang="ts">
  import Field from './Field.svelte'

  interface Props {
    label: string
    min: number
    max: number
    value: number
    unit?: string
    onchange: (value: number) => void
  }

  let { label, min, max, value, unit = '', onchange }: Props = $props()
</script>

<Field label="{label} {value}{unit}">
  <input type="range" {min} {max} {value} oninput={(event) => onchange(event.currentTarget.valueAsNumber)} />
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
