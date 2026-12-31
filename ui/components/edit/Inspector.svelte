<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../../i18n/index.svelte.ts'
  import type { ErrorCode } from '../../state/api.ts'

  interface Props {
    title: string
    /** 上一次修改失敗的原因。 */
    failure: ErrorCode | null
    onclose: () => void
    /** 實際的寬度。 */
    width: number
    children: Snippet
  }

  let { title, failure, onclose, width = $bindable(), children }: Props = $props()

  const reason = $derived(
    failure === null
      ? ''
      : failure === 'offline'
        ? t('editFailedOffline')
        : failure === 'conflict'
          ? t('editFailedConflict')
          : t('editFailed'),
  )
</script>

<aside class="scroll" aria-label={title} bind:offsetWidth={width}>
  <header>
    <h2>{title}</h2>
    <button type="button" aria-label={t('close')} onclick={onclose}>✕</button>
  </header>
  {#if reason}<p class="failure" role="alert">{reason}</p>{/if}
  {@render children()}
</aside>

<style>
  /* 寬視窗放在右側；窄視窗改成底部面板，主畫面縮到它上方，所以不會被蓋住 */
  aside {
    --field-height: 44px;

    flex: 0 0 66%;
    padding: 14px 14px 20px;
    border-top: 1px solid var(--popup-line);
    border-radius: 12px 12px 0 0;
    background: var(--popup);
    box-shadow: 0 -10px 28px rgb(0 0 0 / 0.67);
    overflow: auto;
    z-index: 2;
  }

  header {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 14px;
  }

  h2 {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-size: 15px;
    overflow-wrap: anywhere;
  }

  .failure {
    margin: 0 0 14px;
    padding: 8px 10px;
    border: 1px solid #ffb454;
    border-radius: 6px;
    font-size: 13px;
  }

  @container content (min-width: 640.01px) {
    aside {
      position: absolute;
      inset: 0 0 0 auto;
      width: var(--sidebar-width);
      border-top: 0;
      border-left: 1px solid var(--popup-line);
      border-radius: 0;
      box-shadow: -10px 0 28px rgb(0 0 0 / 0.53);
    }
  }
</style>
