<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'

  interface Props {
    onadd: () => void
    canUndo: boolean
    onundo: () => void
    ondone: () => void
  }

  let { onadd, canUndo, onundo, ondone }: Props = $props()
</script>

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
    .label {
      display: none;
    }
  }
</style>
