<script lang="ts">
  import { t, type MessageKey } from '../i18n/index.svelte.ts'
  import { ApiError, type ErrorCode } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'

  interface Props {
    panel: Panel
    onadded: (id: string) => void
  }

  let { panel, onadded }: Props = $props()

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

<button type="button" disabled={busy} onclick={add}>{t('addPlugin')}</button>
{#if failure}<small class="note failed" role="alert">{failure}</small>{/if}
<small class="note">{t('externalNote')}</small>

<style>
  button {
    width: 100%;
  }

  .failed {
    color: var(--warn);
  }
</style>
