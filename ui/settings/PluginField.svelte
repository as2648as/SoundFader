<script lang="ts">
  import FieldRow from '../components/base/Field.svelte'
  import SelectField from '../components/base/SelectField.svelte'
  import SwitchRow from '../components/base/SwitchRow.svelte'
  import type { Field, Say, SettingValue } from '../state/api.ts'

  interface Props {
    field: Field
    /** 目前要顯示的值；對話框裡是還沒套用的值。 */
    value: SettingValue
    say: (say: Say) => string
    onchange: (value: SettingValue) => void
  }

  let { field, value, say, onchange }: Props = $props()

  const label = $derived(say(field.name))
  const note = $derived(field.note === null ? undefined : say(field.note))

  /** 超出範圍時套用上下限並對齊間隔，看不懂的內容還原成目前的值。 */
  function commitNumber(input: HTMLInputElement, { min, max, step }: Extract<Field, { type: 'number' }>) {
    const typed = input.valueAsNumber
    let next = value as number
    if (!Number.isNaN(typed)) {
      const steps = Math.round((Math.min(max, Math.max(min, typed)) - min) / step)
      // 去掉小數相加的誤差
      next = Number((min + Math.min(steps, Math.floor((max - min) / step + 1e-6)) * step).toFixed(6))
    }
    input.value = String(next)
    if (next !== value) onchange(next)
  }
</script>

{#if field.type === 'switch'}
  <SwitchRow {label} {note} checked={value as boolean} {onchange} />
{:else if field.type === 'choice'}
  <SelectField
    {label}
    {note}
    options={field.items.map(({ id, name }) => ({ value: id, label: say(name) }))}
    value={value as string}
    {onchange}
  />
{:else if field.type === 'number'}
  <FieldRow {label} {note}>
    <input
      type="number"
      value={value as number}
      min={field.min}
      max={field.max}
      step={field.step}
      onchange={(event) => commitNumber(event.currentTarget, field)}
    />
    {field.unit === null ? '' : say(field.unit)}
  </FieldRow>
{:else}
  <FieldRow {label} {note}>
    <input
      type="text"
      class="text"
      autocomplete="off"
      value={value as string}
      maxlength={field.maxLength}
      onchange={(event) => onchange(event.currentTarget.value)}
    />
  </FieldRow>
{/if}

<style>
  input {
    width: 96px;
    color: var(--text);
    user-select: text;
  }

  .text {
    width: 180px;
  }
</style>
