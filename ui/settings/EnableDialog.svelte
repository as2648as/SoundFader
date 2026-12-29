<!-- 外部插件能做的事和一般程式一樣，要先提醒才啟用。 -->
<script lang="ts">
  import Dialog from '../components/base/Dialog.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { hasDevice, type Plugin } from '../state/api.ts'

  interface Props {
    plugin: Plugin
    name: string
    onagree: () => void
    onclose: () => void
  }

  let { plugin, name, onagree, onclose }: Props = $props()
</script>

<Dialog title={t('confirmEnableTitle', { name })} {onclose}>
  {#if hasDevice(plugin)}<p>{t('confirmEnableNote')}</p>{/if}
  {#if plugin.layouts}<p>{t('confirmEnableLayouts')}</p>{/if}
  {#if plugin.styles}<p>{t('confirmEnableStyles')}</p>{/if}
  {#if plugin.widgets}<p>{t('confirmEnableWidgets')}</p>{/if}
  <p>{t('confirmEnableTrust')}</p>
  {#snippet actions()}
    <!-- 預設停在取消，誤按 Enter 才不會啟用 -->
    <!-- svelte-ignore a11y_autofocus -->
    <button type="button" autofocus onclick={onclose}>{t('cancel')}</button>
    <button type="button" class="primary" onclick={onagree}>{t('confirmEnable')}</button>
  {/snippet}
</Dialog>

<style>
  p {
    margin: 0;

    + p {
      margin-top: 8px;
    }
  }
</style>
