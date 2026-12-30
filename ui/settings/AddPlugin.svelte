<!-- 選擇外部插件的資料夾；設定頁與第一次開啟共用 -->
<script lang="ts">
  import { t, type MessageKey } from '../i18n/index.svelte.ts'
  import { ApiError, type ErrorCode } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import Card from './parts/Card.svelte'
  import Section from './parts/Section.svelte'

  interface Props {
    panel: Panel
    /** 只留按鈕；風險在啟用前說明。 */
    compact?: boolean
    onadded: (id: string) => void
  }

  let { panel, compact = false, onadded }: Props = $props()

  /** 沒列出的原因只顯示「無法加入」。 */
  const REASONS: Partial<Record<ErrorCode, MessageKey>> = {
    invalidParams: 'addPluginInvalid',
    unsupported: 'addPluginIncompatible',
    conflict: 'addPluginInUse',
  }

  let busy = $state(false)
  let failure = $state('')

  async function add() {
    busy = true
    failure = ''
    try {
      const { id } = await panel.request('plugin.add', {})
      if (id !== null) onadded(id)
    } catch (error) {
      failure = t((error instanceof ApiError && REASONS[error.code]) || 'addPluginFailed')
    }
    busy = false
  }
</script>

{#if compact}
  <button type="button" disabled={busy} onclick={add}>{t('addPlugin')}</button>
  {#if failure}<small role="alert">{failure}</small>{/if}
{:else}
  <Section>
    {#if failure}<Card icon="alert" title={failure} live="alert" />{/if}
    <Card icon="puzzle-outline" title={t('addPluginTitle')} note={t('externalNote')}>
      {#snippet control()}<button type="button" disabled={busy} onclick={add}>{t('chooseFolder')}</button>{/snippet}
    </Card>
  </Section>
{/if}

<style>
  small {
    display: block;
    margin-top: 8px;
    color: var(--warn);
    font-size: 12px;
  }
</style>
