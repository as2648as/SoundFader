<script lang="ts" generics="T extends string">
  import Field from './Field.svelte'

  interface Props {
    label: string
    options: { value: T; label: string }[]
    value: T
    onchange: (value: T) => void
  }

  let { label, options, value, onchange }: Props = $props()
</script>

<Field {label}>
  <select {value} onchange={(event) => onchange(event.currentTarget.value as T)}>
    {#each options as option (option.value)}<option value={option.value}>{option.label}</option>{/each}
  </select>
</Field>

<style>
  select {
    width: 180px;
    color: var(--text);
  }
</style>
