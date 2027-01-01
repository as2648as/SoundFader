<!-- 工具列右側：目前的排法要放在這裡的按鈕，以及切換排法。放不下時先收起來，見 fit-tools.ts；排法面板裡都找得到 -->
<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Action, Layout, Option, OptionValue } from '../layout-plugins/api.ts'
  import { measuredOf, shownActions, shownOptions, type Measured } from '../layout/arranging.ts'
  import type { Say } from '../state/api.ts'
  import NumberInput from './base/NumberInput.svelte'
  import Segmented from './base/Segmented.svelte'

  interface Props {
    /** 目前的排法。 */
    layout: Layout
    /** 已經補上預設值。 */
    options: Record<string, OptionValue>
    say: (say: Say) => string
    /** 可以選的排法，一按就切換。 */
    layouts: readonly Layout[]
    editing: boolean
    /** 排法面板開著。 */
    open: boolean
    /** 目前畫面上推桿的大小。 */
    measure: () => Measured
    onpreview: (key: string, value: OptionValue) => void
    onoption: (key: string, value: OptionValue) => void
    onlayout: (id: string) => void
    onaction: (action: Action) => void
    onopen: () => void
  }

  let { layout, options, say, layouts, editing, open, measure, onpreview, onoption, onlayout, onaction, onopen }: Props = $props()

  const shown = $derived(shownOptions(layout.options, options))
  const usual = $derived(shown.filter(({ bar }) => bar === true))
  const whenEditing = $derived(editing ? shown.filter(({ bar }) => bar === 'edit') : [])
  const actions = $derived(shownActions(layout, 'overview', editing).filter(({ bar }) => bar))
</script>

{#snippet tool(option: Option, order: number)}
  {const label = $derived(say(option.name))}
  {const value = $derived(options[option.id])}
  <span class="option" data-optional={order} data-tour={order === 1 ? 'view' : undefined}>
    {#if option.type === 'choice' && option.items.every(({ icon }) => icon)}
      <Segmented
        {label}
        options={option.items.map(({ id, name }) => ({ value: id, label: say(name) }))}
        value={String(value)}
        onchange={(to) => onoption(option.id, to)}
      >
        {#snippet icon(value)}
          <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={option.items.find(({ id }) => id === value)!.icon} /></svg>
        {/snippet}
      </Segmented>
    {:else if option.type === 'choice'}
      <select aria-label={label} title={label} value={String(value)} onchange={(event) => onoption(option.id, event.currentTarget.value)}>
        {#each option.items as { id, name } (id)}<option value={id}>{say(name)}</option>{/each}
      </select>
    {:else if option.type === 'switch'}
      <button type="button" class="text" aria-pressed={value === true} title={label} onclick={() => onoption(option.id, value !== true)}>{label}</button>
    {:else if option.type === 'number'}
      <NumberInput
        {label}
        value={value === 'auto' ? undefined : Number(value)}
        start={() => measuredOf(option, measure())}
        min={option.min}
        max={option.max}
        step={option.step}
        width={64}
        onpreview={(to) => onpreview(option.id, to)}
        onchange={(to) => onoption(option.id, to)}
      />
    {/if}
  </span>
{/snippet}

<div class="bar">
  {#each usual as option (`${layout.id} ${option.id}`)}{@render tool(option, 1)}{/each}
  {#each actions as { key, label } (`${layout.id} ${key}`)}
    <span class="option" data-optional="1">
      <button type="button" class="text" title={say(label)} onclick={() => onaction({ kind: 'action', key })}>{say(label)}</button>
    </span>
  {/each}
  <div class="layouts" data-tour="view" role="group" aria-label={t('switchLayout')}>
    {#each layouts as { id, name, icon } (id)}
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
    class="tool more"
    data-opens="layout"
    aria-expanded={open}
    title={t('layoutsAndStyles')}
    aria-label={t('layoutsAndStyles')}
    onclick={onopen}
  >
    <svg width="10" height="10" viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 7.5 6 4l3.5 3.5" /></svg>
  </button>
</div>
<span class="line" aria-hidden="true"></span>
{#each whenEditing as option (`${layout.id} ${option.id}`)}{@render tool(option, 3)}{/each}

<style>
  .bar,
  .layouts {
    display: flex;
    align-items: center;
  }

  .bar {
    gap: 2px;
  }

  .option {
    display: flex;
    align-items: center;
  }

  .bar > .option::after {
    content: '';
    flex: none;
    width: 1px;
    height: 14px;
    margin: 0 5px 0 7px;
    background: var(--line);
  }

  .layouts,
  .option :global(.segmented) {
    gap: 1px;
    border: 0;
    overflow: visible;
  }

  .layouts button,
  .option :global(.segmented button) {
    display: grid;
    place-items: center;
    width: var(--segment-width);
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

  .layouts svg {
    fill: currentColor;
    stroke: none;
  }

  .text,
  select,
  .option :global(input) {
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

  .bar .more {
    width: 18px;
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
