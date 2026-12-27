<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'

  let { onshow }: { onshow: () => void } = $props()
</script>

<div class="notice">
  <span>{t('groupIsHidden')}</span>
  <button type="button" onclick={onshow}>{t('showAgain')}</button>
</div>

<style>
  .notice {
    display: flex;
    flex: none;
    flex-wrap: wrap;
    align-items: center;
    justify-content: center;
    gap: 10px;
    padding: 8px;
    font-size: 13px;
  }
</style>
