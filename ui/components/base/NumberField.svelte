<script lang="ts">
  import Field from './Field.svelte'
  import NumberInput from './NumberInput.svelte'

  interface Props {
    label: string
    min: number
    max: number
    value: number
    unit: string
    onchange: (value: number) => void
  }

  let { label, min, max, value, unit, onchange }: Props = $props()
</script>

<Field {label}>
  <NumberInput {label} {value} {min} {max} step={0.1} width={72} {onchange} />
  {unit}
</Field>
