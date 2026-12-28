<script lang="ts">
  import ColorPicker from '../components/base/ColorPicker.svelte'
  import Segmented from '../components/base/Segmented.svelte'
  import SwitchRow from '../components/base/SwitchRow.svelte'
  import OutputPosition from '../components/OutputPosition.svelte'
  import { locale, t, type MessageKey } from '../i18n/index.svelte.ts'
  import { textOf } from '../layout/arranging.ts'
  import type { SettingsChange } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'
  import Background from './Background.svelte'
  import { EFFECTS } from '../style-plugins/kit/effects.ts'
  import FaderPreview from './FaderPreview.svelte'
  import StyleOptions from './StyleOptions.svelte'

  let { panel, scenery }: { panel: Panel; scenery: Scenery } = $props()

  const settings = $derived(panel.settings)
  const update = (change: SettingsChange) => panel.updateSettings(change)

  const ACCENTS = ['#35e0c2', '#58a6ff', '#a78bfa', '#ff7ad9', '#ffb454', '#8fd14f']
  /** 樣式超過這個數量時，並排的按鈕放不下。 */
  const MOST_BUTTONS = 5

  const { style } = $derived(panel)
  const styles = $derived(panel.styles.map(({ id, name }) => ({ value: id, label: textOf(name, locale.current) })))

  /** 特效只有靜音與過載時看得出差別，改了就切過去。 */
  let overloaded = $state(false)
</script>

{#snippet choice<T extends string>(
  title: MessageKey,
  options: [value: T, label: MessageKey][],
  value: T,
  onchange: (value: T) => void,
)}
  <h3>{t(title)}</h3>
  <Segmented
    label={t(title)}
    options={options.map(([value, label]) => ({ value, label: t(label) }))}
    {value}
    {onchange}
  />
{/snippet}

<Background {panel} {scenery} />
<h3>{t('outputPosition')}</h3>
<div>
  <OutputPosition position={settings.outputPosition} onchange={(outputPosition) => update({ outputPosition })} />
</div>
<h3>{t('accent')}</h3>
<ColorPicker
  label={t('accent')}
  customLabel={t('customColor')}
  colors={ACCENTS}
  value={settings.accent}
  onchange={(accent) => update({ accent })}
/>
<div class="faders">
  <div class="choices">
    {@render choice(
      'faderTitle',
      [
        ['text', 'titleText'],
        ['icon', 'titleIcon'],
        ['both', 'titleBoth'],
      ],
      settings.title ?? 'text',
      (title) => update({ title }),
    )}
    <SwitchRow
      label={t('showSolo')}
      checked={settings.soloButton}
      onchange={(soloButton) => update({ soloButton })}
    />
    <h3>{t('faderStyle')}</h3>
    {#if styles.length === 0}
      <small class="note">{t('noStyles')}</small>
    {:else if styles.length <= MOST_BUTTONS}
      <Segmented label={t('faderStyle')} options={styles} value={style.id} onchange={panel.chooseStyle} />
    {:else}
      <select aria-label={t('faderStyle')} value={style.id} onchange={(event) => panel.chooseStyle(event.currentTarget.value)}>
        {#each styles as { value, label } (value)}<option {value}>{label}</option>{/each}
      </select>
    {/if}
    <StyleOptions
      {style}
      options={panel.styleOptionsOf(style)}
      onoption={(key, value) => {
        if (key === EFFECTS.key) overloaded = true
        panel.setStyleOption(key, value)
      }}
    />
  </div>
  <FaderPreview {panel} bind:overloaded />
</div>

<style>
  .faders {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(224px, 45%);
    align-items: start;
    gap: 20px;
    margin-top: 24px;
  }

  .choices > :global(h3:first-child) {
    margin-top: 0;
  }

  @container pane (max-width: 440px) {
    .faders {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
    }
  }
</style>
