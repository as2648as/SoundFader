<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { BackgroundChange } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Scenery } from '../state/scenery.svelte.ts'
  import ImageSettings from './ImageSettings.svelte'
  import LookFields from './LookFields.svelte'
  import Card from './parts/Card.svelte'
  import Pick from './parts/Pick.svelte'
  import Row from './parts/Row.svelte'
  import Tiles from './parts/Tiles.svelte'
  import Wide from './parts/Wide.svelte'

  let { panel, scenery }: { panel: Panel; scenery: Scenery } = $props()

  const background = $derived(panel.settings.background)
  const update = (change: BackgroundChange) => panel.updateSettings({ background: change })
  const KINDS = ['solid', 'mica', 'acrylic', 'image'] as const
  const DEPTHS = ['even', 'layered'] as const
</script>

{#snippet picture(kind: (typeof KINDS)[number])}<i class={kind}></i>{/snippet}

<Card icon="wallpaper" title={t('background')}>
  <Wide>
    <Tiles
      label={t('background')}
      options={KINDS.map((value) => ({ value, label: t(value) }))}
      value={background.source}
      {picture}
      onchange={(source) => update({ source })}
    />
  </Wide>
  {#if background.source === 'mica'}
    <LookFields look={background.mica} note={scenery.hasWallpaper ? undefined : t('noWallpaper')} onchange={(mica) => update({ mica })} />
  {:else if background.source === 'acrylic'}
    <LookFields look={background.acrylic} dimOnly note={t('acrylicNote')} onchange={(acrylic) => update({ acrylic })} />
  {:else if background.source === 'image'}
    <ImageSettings {panel} {scenery} />
  {/if}
  <!-- 純色時兩種相同 -->
  {#if background.source !== 'solid'}
    <Row title={t('depth')} note={t('depthNote')}>
      <Pick label={t('depth')} options={DEPTHS.map((value) => ({ value, label: t(`depth.${value}`) }))} value={background.depth} onchange={(depth) => update({ depth })} />
    </Row>
  {/if}
</Card>

<style>
  /* 示意圖：同一張風景，畫出每種背景透出來的樣子 */
  i {
    --scene:
      linear-gradient(transparent 62%, #1d3a34 62%), radial-gradient(circle at 74% 34%, #ffd9a0 0 9%, transparent 10%),
      linear-gradient(#3b6ea8, #e79a7c);

    position: relative;
    width: 100%;
    max-width: 104px;
    height: 44px;
    border-radius: 4px;
    background: var(--bg);
    overflow: hidden;

    &::before,
    &::after {
      content: '';
      position: absolute;
      inset: 0;
    }
  }

  .mica::before {
    inset: -12px;
    background: var(--scene);
    filter: blur(8px);
  }

  .mica::after {
    background: rgb(13 16 23 / 0.6);
  }

  .acrylic::before {
    background: var(--scene);
    filter: blur(3px);
  }

  .acrylic::after {
    background: rgb(13 16 23 / 0.4);
  }

  .image::before {
    background: var(--scene);
  }
</style>
