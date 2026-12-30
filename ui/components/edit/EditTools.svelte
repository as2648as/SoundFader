<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import { withKeys } from '../../shortcuts/keyboard.svelte.ts'

  interface Props {
    onadd: () => void
    canUndo: boolean
    /** 復原的快捷鍵。 */
    undoKeys?: string | null
    onundo: () => void
    ondone: () => void
  }

  let { onadd, canUndo, undoKeys, onundo, ondone }: Props = $props()

  const undo = $derived(withKeys(t('undoStep'), undoKeys))
</script>

<button type="button" title={t('addFader')} aria-label={t('addFader')} onclick={onadd}>
  ＋<span data-optional="6">&nbsp;{t('addFader')}</span>
</button>
<button type="button" class="tool" data-undo disabled={!canUndo} title={undo} aria-label={undo} onclick={onundo}>
  <svg class="round" width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
    <path d="M5.5 2.5 2.5 5.5l3 3M2.5 5.5h7a4 4 0 0 1 0 8h-4" />
  </svg>
</button>
<button type="button" class="primary" data-done onclick={ondone}>{t('done')}</button>

<style>
  button:not(.tool) {
    min-height: 24px;
    padding-block: 0;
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
</style>
