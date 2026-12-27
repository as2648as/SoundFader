<script lang="ts">
  import Field from './Field.svelte'

  interface Props {
    label: string
    note?: string
    checked: boolean
    onchange: (checked: boolean) => void
  }

  let { label, note, checked, onchange }: Props = $props()
</script>

<Field {label} {note}>
  <input type="checkbox" {checked} onchange={(event) => onchange(event.currentTarget.checked)} />
</Field>

<style>
  input {
    display: block;
    width: 18px;
    height: 18px;
    min-height: 0;
    accent-color: var(--live);
  }
</style>
