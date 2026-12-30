<script lang="ts">
  import ColorPicker from '../components/base/ColorPicker.svelte'
  import Segmented from '../components/base/Segmented.svelte'
  import SwitchRow from '../components/base/SwitchRow.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { SettingsChange } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'
  import Background from './Background.svelte'

  let { panel, scenery }: { panel: Panel; scenery: Scenery } = $props()

  const settings = $derived(panel.settings)
  const update = (change: SettingsChange) => panel.updateSettings(change)

  /** 沒有指定標題的樣子。 */
  const AUTO = 'auto'
  const ACCENTS = ['#35e0c2', '#58a6ff', '#a78bfa', '#ff7ad9', '#ffb454', '#8fd14f']
</script>

<Background {panel} {scenery} />
<h3>{t('accent')}</h3>
<ColorPicker
  label={t('accent')}
  customLabel={t('customColor')}
  colors={ACCENTS}
  value={settings.accent}
  onchange={(accent) => update({ accent })}
/>
<h3>{t('faderTitle')}</h3>
<Segmented
  label={t('faderTitle')}
  options={[
    { value: AUTO, label: t('titleAuto') },
    { value: 'text', label: t('titleText') },
    { value: 'icon', label: t('titleIcon') },
    { value: 'both', label: t('titleBoth') },
  ]}
  value={settings.title ?? AUTO}
  onchange={(title) => update({ title: title === AUTO ? null : title })}
/>
{#if settings.title === null}<small class="note">{t('titleAutoHint')}</small>{/if}
<SwitchRow label={t('showSolo')} checked={settings.soloButton} onchange={(soloButton) => update({ soloButton })} />
