<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { BackgroundChange } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'
  import ImageSettings from './ImageSettings.svelte'
  import LookFields from './LookFields.svelte'

  let { panel, scenery }: { panel: Panel; scenery: Scenery } = $props()

  const background = $derived(panel.settings.background)
  const update = (change: BackgroundChange) => panel.updateSettings({ background: change })
  const KINDS = ['solid', 'mica', 'acrylic', 'image'] as const
</script>

<h3>{t('background')}</h3>
<div class="tiles" role="group" aria-label={t('background')}>
  {#each KINDS as kind (kind)}
    <button
      type="button"
      aria-pressed={kind === background.source}
      onclick={() => update({ source: kind })}>{t(kind)}</button
    >
  {/each}
</div>
{#if background.source === 'mica'}
  <LookFields look={background.mica} onchange={(mica) => update({ mica })} />
  {#if !scenery.hasWallpaper}<small class="note" role="status">{t('noWallpaper')}</small>{/if}
{:else if background.source === 'acrylic'}
  <LookFields look={background.acrylic} dimOnly onchange={(acrylic) => update({ acrylic })} />
  <small class="note">{t('acrylicNote')}</small>
{:else if background.source === 'image'}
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
