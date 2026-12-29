<!-- 工具列右側：目前的排法要放在這裡的按鈕，以及切換排法。放不下時先收起來，見 fit-tools.ts；排法面板裡都找得到 -->
<script lang="ts">
  import { locale, t } from '../i18n/index.svelte.ts'
  import type { Action, Layout, Option, OptionValue, Text } from '../layout-plugins/api.ts'
  import { shownOptions, textOf } from '../layout/arranging.ts'
  import Segmented from './base/Segmented.svelte'

  interface Props {
    /** 目前的排法。 */
    layout: Layout
    /** 已經補上預設值。 */
    options: Record<string, OptionValue>
    /** 一按就切換的排法。 */
    pinned: readonly Layout[]
    editing: boolean
    /** 排法面板開著。 */
    open: boolean
    onoption: (key: string, value: OptionValue) => void
    onlayout: (id: string) => void
    onaction: (action: Action) => void
    onopen: () => void
  }

  let { layout, options, pinned, editing, open, onoption, onlayout, onaction, onopen }: Props = $props()

  const say = (text: Text) => textOf(text, locale.current)
  const shown = $derived(shownOptions(layout, options))
  const usual = $derived(shown.filter(({ bar }) => bar === true))
  const whenEditing = $derived(editing ? shown.filter(({ bar }) => bar === 'edit') : [])
  const actions = $derived((layout.actions ?? []).filter(({ bar }) => bar))
</script>

{#snippet tool(option: Option, order: number)}
  {const label = $derived(say(option.label))}
  {const value = $derived(options[option.key])}
  <span class="option" data-optional={order} data-tour={order === 1 ? 'view' : undefined}>
    {#if option.type === 'choice' && option.choices.every(({ icon }) => icon)}
      <Segmented
        {label}
        options={option.choices.map((choice) => ({ value: choice.value, label: say(choice.label) }))}
        value={String(value)}
        onchange={(to) => onoption(option.key, to)}
      >
        {#snippet icon(value)}
          <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={option.choices.find((choice) => choice.value === value)!.icon} /></svg>
        {/snippet}
      </Segmented>
    {:else if option.type === 'choice'}
      <select aria-label={label} title={label} value={String(value)} onchange={(event) => onoption(option.key, event.currentTarget.value)}>
        {#each option.choices as choice (choice.value)}<option value={choice.value}>{say(choice.label)}</option>{/each}
      </select>
    {:else if option.type === 'toggle'}
      <button type="button" class="text" aria-pressed={value === true} title={label} onclick={() => onoption(option.key, value !== true)}>{label}</button>
    {:else}
      <input
        type="number"
        min={option.min}
        max={option.max}
        step={option.step}
        value={value === 'auto' ? '' : Number(value)}
        aria-label={label}
        title={label}
        onchange={({ currentTarget }) => (currentTarget.validity.valid && currentTarget.value !== '' ? onoption(option.key, currentTarget.valueAsNumber) : (currentTarget.value = value === 'auto' ? '' : String(value)))}
      />
    {/if}
  </span>
{/snippet}

<div class="bar">
  {#each usual as option (`${layout.id} ${option.key}`)}{@render tool(option, 1)}{/each}
  {#each actions as { key, label } (`${layout.id} ${key}`)}
    <span class="option" data-optional="1">
      <button type="button" class="text" title={say(label)} onclick={() => onaction({ kind: 'action', key })}>{say(label)}</button>
    </span>
  {/each}
  <div class="pins" data-tour="view" role="group" aria-label={t('switchLayout')}>
    {#each pinned as { id, name, icon } (id)}
      <button
        type="button"
        aria-pressed={id === layout.id}
        data-layout={id}
        data-optional={id === layout.id ? undefined : 2}
        title={say(name)}
        aria-label={say(name)}
        onclick={() => onlayout(id)}
      >
        <svg width="18" height="12" viewBox="0 0 34 22" aria-hidden="true"><path d={icon} /></svg>
      </button>
    {/each}
  </div>
  <button
    type="button"
    class="more"
    data-opens="layout"
    aria-expanded={open}
    title={t('layoutsAndOptions')}
    aria-label={t('layoutsAndOptions')}
    onclick={onopen}
  >
    <svg width="10" height="10" viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 7.5 6 4l3.5 3.5" /></svg>
  </button>
</div>
<span class="line" aria-hidden="true"></span>
{#each whenEditing as option (`${layout.id} ${option.key}`)}{@render tool(option, 3)}{/each}

<style>
  .bar,
  .pins {
    display: flex;
    align-items: center;
  }

  .option {
    display: flex;
    align-items: center;
  }

  .line,
  .bar > .option::after {
    content: '';
    flex: none;
    width: 1px;
    height: 14px;
    background: var(--line);
  }

  .bar > .option::after {
    margin: 0 6px;
  }

  /* 放不下時由 fit-tools.ts 收起來 */
  .option:global([hidden]),
  .pins button:global([hidden]) {
    display: none;
  }

  .pins,
  .option :global(.segmented) {
    gap: 1px;
    border: 0;
    overflow: visible;
  }

  .pins button,
  .option :global(.segmented button) {
    display: grid;
    place-items: center;
    width: var(--segment-width, 30px);
    min-height: var(--segment-height);
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--dim);

    &:global(:is(:hover, :focus-visible, [aria-pressed='true'])) {
      background: var(--raise);
      color: var(--text);
    }
  }

  .pins svg {
    fill: currentColor;
    stroke: none;
  }

  .text,
  select,
  input {
    max-width: 130px;
    min-height: var(--segment-height);
    padding: 0 8px;
    border-color: transparent;
    border-radius: 6px;
    background: none;
    color: var(--dim);
    font-size: 12px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;

    &:is(:hover, :focus-visible, [aria-pressed='true']) {
      background: var(--raise);
      color: var(--text);
    }
  }

  input {
    width: 64px;
  }

  .more {
    display: grid;
    place-items: center;
    width: 20px;
    min-height: var(--segment-height);
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--dim);

    &:is(:hover, :focus-visible, [aria-expanded='true']) {
      background: var(--raise);
      color: var(--text);
    }
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }

  .more svg {
    stroke-width: 1.5;
  }
</style>
