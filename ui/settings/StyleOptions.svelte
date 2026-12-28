<!-- 一種推桿樣式的選項；外觀頁與插件頁共用，改的是同一份設定 -->
<script lang="ts">
  import RangeField from '../components/base/RangeField.svelte'
  import Segmented from '../components/base/Segmented.svelte'
  import SwitchRow from '../components/base/SwitchRow.svelte'
  import { locale } from '../i18n/index.svelte.ts'
  import { textOf } from '../layout/arranging.ts'
  import type { OptionValue, ReadyStyle, Text } from '../style-plugins/api.ts'

  interface Props {
    style: ReadyStyle
    /** 已經補上預設值。 */
    options: Record<string, OptionValue>
    onoption: (key: string, value: OptionValue) => void
  }

  let { style, options, onoption }: Props = $props()

  /** 選項超過這個數量時，並排的按鈕放不下。 */
  const MOST_BUTTONS = 5

  const say = (text: Text) => textOf(text, locale.current)
</script>

{#each style.options ?? [] as option (`${style.id} ${option.key}`)}
  {const label = $derived(say(option.label))}
  {const value = $derived(options[option.key])}
  {#if option.type === 'toggle'}
    <SwitchRow {label} checked={value === true} onchange={(on) => onoption(option.key, on)} />
  {:else if option.type === 'number'}
    <RangeField {label} min={option.min} max={option.max} step={option.step} value={Number(value)} onchange={(to) => onoption(option.key, to)} />
  {:else}
    {const choices = $derived(option.choices.map((choice) => ({ value: choice.value, label: say(choice.label) })))}
    {const note = $derived(option.choices.find((choice) => choice.value === value)?.note)}
    <h3>{label}</h3>
    {#if choices.length <= MOST_BUTTONS}
      <Segmented {label} options={choices} value={String(value)} onchange={(to) => onoption(option.key, to)} />
    {:else}
      <select aria-label={label} value={String(value)} onchange={(event) => onoption(option.key, event.currentTarget.value)}>
        {#each choices as choice (choice.value)}<option value={choice.value}>{choice.label}</option>{/each}
      </select>
    {/if}
    {#if note}<small class="note">{say(note)}</small>{/if}
  {/if}
{/each}
