<script lang="ts">
  import ColorPicker from '../components/base/ColorPicker.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'
  import Background from './Background.svelte'
  import Card from './parts/Card.svelte'
  import Section from './parts/Section.svelte'
  import Toggle from './parts/Toggle.svelte'

  let { panel, scenery }: { panel: Panel; scenery: Scenery } = $props()

  const ACCENTS = ['#35e0c2', '#58a6ff', '#a78bfa', '#ff7ad9', '#ffb454', '#8fd14f']
</script>

<Section>
  <Background {panel} {scenery} />
  <Card icon="palette" title={t('accent')}>
    {#snippet control()}
      <ColorPicker
        label={t('accent')}
        customLabel={t('customColor')}
        colors={ACCENTS}
        value={panel.settings.accent}
        onchange={(accent) => panel.updateSettings({ accent })}
      />
    {/snippet}
  </Card>
  <Card icon="alpha-s-box-outline" title={t('showSolo')} note={t('soloNote')}>
    {#snippet control()}
      <Toggle label={t('showSolo')} checked={panel.settings.soloButton} onchange={(soloButton) => panel.updateSettings({ soloButton })} />
    {/snippet}
  </Card>
</Section>
