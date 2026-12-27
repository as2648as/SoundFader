<script lang="ts">
  import RangeField from '../components/base/RangeField.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'
  import ImageSettings from './ImageSettings.svelte'

  let { panel, scenery }: { panel: Panel; scenery: Scenery } = $props()

  const settings = $derived(panel.settings)
  const KINDS = ['solid', 'mica', 'acrylic', 'image'] as const
</script>

<h3>{t('background')}</h3>
<div class="tiles" role="group" aria-label={t('background')}>
  {#each KINDS as kind (kind)}
    <button
      type="button"
      aria-pressed={kind === settings.background}
      onclick={() => panel.updateSettings({ background: kind })}>{t(kind)}</button
    >
  {/each}
</div>
{#if settings.background === 'mica'}
  <RangeField
    label={t('blur')}
    min={0}
    max={100}
    value={settings.micaBlur}
    onchange={(micaBlur) => panel.updateSettings({ micaBlur })}
  />
  {#if !scenery.hasWallpaper}<small class="note" role="status">{t('noWallpaper')}</small>{/if}
{:else if settings.background === 'acrylic'}
  <RangeField
    label={t('transparency')}
    min={0}
    max={75}
    unit="%"
    value={settings.acrylicTransparency}
    onchange={(acrylicTransparency) => panel.updateSettings({ acrylicTransparency })}
  />
  <small class="note">{t('acrylicNote')}</small>
{:else if settings.background === 'image'}
  <ImageSettings {panel} {scenery} />
{/if}

<style>
  .tiles {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 8px;
  }

  button {
    min-width: 0;
    min-height: 44px;
    padding: 6px 8px;

    &[aria-pressed='true'] {
      border-color: var(--live);
      box-shadow: inset 0 0 0 1px var(--live);
    }
  }

  @container panel (max-width: 640px) {
    .tiles {
      grid-template-columns: 1fr 1fr;
    }
  }
</style>
