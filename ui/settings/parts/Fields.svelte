<!--
  插件宣告的設定，以及排法、樣式與小工具的選項：作者只寫名稱、說明與種類，控制項由這裡依種類決定。
  依其他設定目前的值，只列出有作用的。
-->
<script lang="ts">
  import { nearest, shownOptions } from '../../layout/arranging.ts'
  import type { FieldShape, Say, SettingValue } from '../../state/api.ts'
  import Card from './Card.svelte'
  import NumberBox from './NumberBox.svelte'
  import Pick from './Pick.svelte'
  import Row from './Row.svelte'
  import SplitRows from './SplitRows.svelte'
  import Toggle from './Toggle.svelte'

  interface Props {
    fields: readonly FieldShape[] | undefined
    /** 已經補上預設值。 */
    values: Readonly<Record<string, SettingValue>>
    say: (say: Say) => string
    /** 拖動滑桿時馬上送出。 */
    live?: boolean
    /** 每個設定各自一張卡片；沒寫時是卡片裡的子項目。 */
    cards?: boolean
    /** 主畫面上量到的推桿高度；沒有時是 undefined。 */
    faderHeight?: number
    onchange: (id: string, value: SettingValue) => void
  }

  let { fields, values, say, live = false, cards = false, faderHeight, onchange }: Props = $props()

  type Numeric = Extract<FieldShape, { type: 'number' }>

  /** 自動時顯示量到的；量不到時沒有。 */
  function numberOf(field: Numeric): number | undefined {
    const value = values[field.id]
    if (value !== 'auto') return Number(value)
    return field.measure === 'faderHeight' && faderHeight !== undefined ? nearest(field, faderHeight) : undefined
  }

  const noteOf = (field: FieldShape) => {
    const chosen = field.type === 'choice' ? field.items.find(({ id }) => id === values[field.id])?.note : undefined
    const note = chosen ?? field.note
    return note ? say(note) : undefined
  }

</script>

{#snippet line(field: FieldShape, control: import('svelte').Snippet, disabled = false)}
  {const title = $derived(say(field.name))}
  {#if cards}
    <Card {title} note={noteOf(field)} {disabled} {control} />
  {:else}
    <Row {title} note={noteOf(field)} {disabled}>{@render control()}</Row>
  {/if}
{/snippet}

{#each shownOptions(fields, values) as field (field.id)}
  {const label = $derived(say(field.name))}
  {const value = $derived(values[field.id])}
  {const change = (next: SettingValue) => onchange(field.id, next)}
  {#if field.type === 'switch'}
    {#snippet control()}<Toggle {label} checked={value === true} onchange={change} />{/snippet}
    {@render line(field, control)}
  {:else if field.type === 'choice'}
    {#snippet control()}
      <Pick {label} options={field.items.map(({ id, name }) => ({ value: id, label: say(name) }))} value={String(value)} onchange={change} />
    {/snippet}
    {@render line(field, control)}
  {:else if field.type === 'number'}
    {const { min, max, step, unit, auto } = $derived(field)}
    {const number = $derived(numberOf(field))}
    {#if auto}
      {#snippet automatic()}
        <Toggle label={say(auto)} checked={value === 'auto'} onchange={(on) => change(on ? 'auto' : (number ?? min))} />
      {/snippet}
      {#if cards}
        <Card title={say(auto)} control={automatic} />
      {:else}
        <Row title={say(auto)}>{@render automatic()}</Row>
      {/if}
    {/if}
    {#snippet control()}<NumberBox {label} value={number} {min} {max} {step} unit={unit ? say(unit) : undefined} {live} onchange={change} />{/snippet}
    {@render line(field, control, value === 'auto')}
  {:else if field.type === 'split'}
    <SplitRows {label} note={field.note ? say(field.note) : ''} size={field.size} auto={field.auto} value={String(value)} onchange={change} />
  {:else}
    {#snippet control()}
      <input
        type="text"
        autocomplete="off"
        aria-label={label}
        value={String(value)}
        maxlength={field.maxLength}
        onchange={(event) => change(event.currentTarget.value)}
      />
    {/snippet}
    {@render line(field, control)}
  {/if}
{/each}

<style>
  input {
    width: var(--set-wide);
    min-height: 32px;
    max-width: 100%;
    color: var(--text);
    user-select: text;
  }
</style>
