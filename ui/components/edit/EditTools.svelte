<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Settings } from '../../state/api.ts'
  import Segmented from '../base/Segmented.svelte'

  interface Props {
    vertical: boolean
    align: Settings['align']
    onalign: (align: Settings['align']) => void
    onadd: () => void
    canUndo: boolean
    onundo: () => void
    ondone: () => void
  }

  let { vertical, align, onalign, onadd, canUndo, onundo, ondone }: Props = $props()

  const ALIGN_PATHS = {
    left: 'M2 2v12M4.5 4.5H7v7H4.5zM9.5 4.5H12v7H9.5z',
    center: 'M8 1.5v13M3 4.5h2.5v7H3zM10.5 4.5H13v7h-2.5z',
    right: 'M14 2v12M4 4.5h2.5v7H4zM9 4.5h2.5v7H9z',
  }
</script>

{#snippet picture(value: Settings['align'])}
  <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d={ALIGN_PATHS[value]} /></svg>
{/snippet}

{#if vertical}
  <span class="align">
    <Segmented
      label={t('alignFaders')}
      options={[
        { value: 'left', label: t('alignFadersLeft') },
        { value: 'center', label: t('alignFadersCenter') },
        { value: 'right', label: t('alignFadersRight') },
      ]}
      value={align}
      onchange={onalign}
      icon={picture}
    />
  </span>
{/if}
<button type="button" title={t('addFader')} aria-label={t('addFader')} onclick={onadd}>
  ＋<span class="label">&nbsp;{t('addFader')}</span>
</button>
<button type="button" class="tool" data-undo disabled={!canUndo} title={t('undoStep')} aria-label={t('undoStep')} onclick={onundo}>
  <svg class="round" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
    <path d="M5.5 2.5 2.5 5.5l3 3M2.5 5.5h7a4 4 0 0 1 0 8h-4" />
  </svg>
</button>
<button type="button" class="primary" data-done onclick={ondone}>{t('done')}</button>

<style>
  .align {
    display: flex;
  }

  button:not(.tool) {
    min-height: 28px;
    font-size: 12px;
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.3;
  }

  .round {
    stroke-linecap: round;
    stroke-linejoin: round;
  }

  @container panel (max-width: 720px) {
    .align,
    .label {
      display: none;
    }
  }
</style>
