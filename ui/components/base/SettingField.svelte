<!-- 一個設定；寫法見 docs/plugin-page.md 的「設定」 -->
<script lang="ts">
  import { nearest } from '../../layout/arranging.ts'
  import type { FieldShape, Say, SettingValue } from '../../state/api.ts'
  import FieldRow from './Field.svelte'
  import Segmented from './Segmented.svelte'
  import SplitField from './SplitField.svelte'
  import SwitchRow from './SwitchRow.svelte'

  interface Props {
    field: FieldShape
    value: SettingValue
    say: (say: Say) => string
    live?: boolean
    faderHeight?: number
    onchange: (value: SettingValue) => void
  }

  let { field, value, say, live = false, faderHeight, onchange }: Props = $props()

  /** 超過這個數量時，並排的按鈕放不下。 */
  const MOST_BUTTONS = 5
  /** 超過這麼多格時，拉桿移動一點就差太多，只能輸入。 */
  const MOST_STEPS = 1000

  const label = $derived(say(field.name))
  const note = $derived(field.note ? say(field.note) : undefined)

  /** 數字欄位顯示的值；自動而且量不到時沒有。 */
  const number = $derived.by(() => {
    if (field.type !== 'number') return undefined
    if (value !== 'auto') return Number(value)
    return field.measure === 'faderHeight' && faderHeight !== undefined ? nearest(field, faderHeight) : undefined
  })

  /** 超出範圍時套用上下限並對齊間隔，看不懂的內容還原成目前的值。 */
  function commit(input: HTMLInputElement, range: Parameters<typeof nearest>[0]) {
    const typed = input.valueAsNumber
    const next = Number.isNaN(typed) ? number : nearest(range, typed)
    input.value = next === undefined ? '' : String(next)
    if (next !== undefined && next !== number) onchange(next)
  }
</script>

{#if field.type === 'switch'}
  <SwitchRow {label} {note} checked={value === true} {onchange} />
{:else if field.type === 'choice'}
  {const { items } = $derived(field)}
  {const chosen = $derived(items.find(({ id }) => id === value)?.note)}
  <div class="row">
    <span>{label}{#if note}<small>{note}</small>{/if}</span>
    {#if items.length > MOST_BUTTONS}
      <select aria-label={label} value={String(value)} onchange={(event) => onchange(event.currentTarget.value)}>
        {#each items as { id, name } (id)}<option value={id}>{say(name)}</option>{/each}
      </select>
    {:else}
      {#snippet picture(id: string)}
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={items.find((item) => item.id === id)!.icon} /></svg>
      {/snippet}
      <Segmented
        {label}
        options={items.map(({ id, name }) => ({ value: id, label: say(name) }))}
        value={String(value)}
        icon={items.every(({ icon }) => icon) ? picture : undefined}
        {onchange}
      />
    {/if}
    {#if chosen}<small class="chosen">{say(chosen)}</small>{/if}
  </div>
{:else if field.type === 'number'}
  {const { min, max, step = 1, unit, auto } = $derived(field)}
  <div class="row">
    <span>{label}{#if note}<small>{note}</small>{/if}</span>
    <span class="typed">
      <input type="number" aria-label={label} {min} {max} {step} value={number ?? ''} onchange={(event) => commit(event.currentTarget, { min, max, step })} />
      {unit ? say(unit) : ''}
    </span>
    {#if (max - min) / step <= MOST_STEPS}
      <!-- 範圍要寫在值前面，否則會先被預設的上限 100 截斷 -->
      <input
        type="range"
        aria-label={label}
        {min}
        {max}
        {step}
        value={number ?? min}
        oninput={live ? (event) => onchange(event.currentTarget.valueAsNumber) : undefined}
        onchange={live ? undefined : (event) => onchange(event.currentTarget.valueAsNumber)}
      />
    {/if}
    {#if auto}
      <label class="auto">
        <input type="checkbox" checked={value === 'auto'} onchange={(event) => onchange(event.currentTarget.checked ? 'auto' : (number ?? min))} />
        {say(auto)}
      </label>
    {/if}
  </div>
{:else if field.type === 'split'}
  <SplitField {label} {note} size={field.size} auto={field.auto} value={String(value)} {onchange} />
{:else}
  <FieldRow {label} {note}>
    <input
      type="text"
      class="text"
      autocomplete="off"
      value={String(value)}
      maxlength={field.maxLength}
      onchange={(event) => onchange(event.currentTarget.value)}
    />
  </FieldRow>
{/if}

<style>
  /* 和 Field.svelte 相同的一列；放不下時控制項換到下一行 */
  .row {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px 20px;
    min-height: var(--field-height, 48px);
    padding-block: var(--field-padding, 6px);
    border-bottom: 1px solid var(--field-line, var(--line));

    > :global(.segmented) {
      flex-wrap: wrap;
      max-width: 100%;
    }
  }

  small {
    display: block;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }

  .chosen {
    flex-basis: 100%;
  }

  .typed {
    color: var(--dim);
  }

  input {
    color: var(--text);
  }

  input[type='number'] {
    width: 96px;
    user-select: text;
  }

  .text {
    width: 180px;
    user-select: text;
  }

  select {
    width: 180px;
    color: var(--text);
  }

  input[type='range'] {
    flex-basis: 100%;
    min-width: 0;
    min-height: 24px;
    padding: 0;
    border: 0;
    background: none;
    accent-color: var(--live);
  }

  .auto {
    display: flex;
    align-items: center;
    gap: 7px;
    cursor: pointer;
  }

  input[type='checkbox'] {
    width: 16px;
    height: 16px;
    min-height: 0;
    accent-color: var(--live);
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }
</style>
