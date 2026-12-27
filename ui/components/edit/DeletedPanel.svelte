<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Editor, Selection } from '../../state/editor.svelte.ts'

  let { editor, deleted }: { editor: Editor; deleted: Extract<Selection, { kind: 'deleted' }> } = $props()
</script>

<p>{t('deletedHint', { name: deleted.name })}</p>
<button type="button" class="primary" onclick={() => void editor.undo(deleted)}>{t('undoDelete')}</button>

<style>
  p {
    margin: 0 0 14px;
  }
</style>
