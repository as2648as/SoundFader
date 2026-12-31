<script lang="ts">
  import Field from './Field.svelte'

  interface Props {
    label: string
    note?: string
    checked: boolean
    disabled?: boolean
    /** 要等別的事同意才改變：先恢復原狀，由 `checked` 決定。 */
    waits?: boolean
    onchange: (checked: boolean) => void
  }

  let { label, note, checked, disabled = false, waits = false, onchange }: Props = $props()
</script>

<Field {label} {note}>
  <input
    type="checkbox"
    {checked}
    {disabled}
    onchange={(event) => {
      const on = event.currentTarget.checked
      if (waits) event.currentTarget.checked = checked
      onchange(on)
    }}
  />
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
