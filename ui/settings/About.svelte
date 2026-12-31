<script lang="ts">
  import Progress from '../components/Progress.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { UpdateMode } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import Card from './parts/Card.svelte'
  import Pick from './parts/Pick.svelte'
  import Row from './parts/Row.svelte'
  import Section from './parts/Section.svelte'
  import Toggle from './parts/Toggle.svelte'
  import Wide from './parts/Wide.svelte'

  let { panel, ontour }: { panel: Panel; ontour: () => void } = $props()

  const update = $derived(panel.snapshot.update)
  const isWorking = $derived(['checking', 'downloading', 'installing'].includes(update.state))
  const isFound = $derived(update.state === 'available' || update.state === 'ready')

  /** 免安裝版只能提示；和安裝版共用設定時，可能已經選了別的。 */
  const modes: UpdateMode[] = $derived(update.canInstall ? ['ask', 'onQuit', 'auto', 'off'] : ['ask', 'off'])
  const mode = $derived(modes.includes(panel.settings.updateMode) ? panel.settings.updateMode : 'ask')

  const status = $derived.by(() => {
    const found = update.version ?? ''
    const version = update.beta ? t('update.beta', { version: found }) : found
    switch (update.state) {
      case 'checking':
        return t('updateChecking')
      case 'latest':
        return t('updateLatest')
      case 'failed':
        return update.problem === null ? '' : panel.say(update.problem)
      case 'ready':
        if (mode === 'onQuit') return t('updateReady', { version })
        if (mode === 'auto') return t('updateReadyAuto', { version })
        return t('update.available', { version })
      case 'available':
        return t('update.available', { version })
      default:
        return ''
    }
  })

  let opening = $state('')
  let exporting = $state(false)
  /** 上一次匯出的結果。 */
  let exported = $state<{ text: string; failed: boolean } | null>(null)

  const reason = (error: unknown) => (error instanceof Error ? error.message : String(error))

  async function openLogs() {
    opening = ''
    try {
      await panel.request('logs.open', {})
    } catch (error) {
      opening = t('openLogsFailed', { reason: reason(error) })
    }
  }

  async function exportLogs() {
    exporting = true
    exported = null
    try {
      const { saved } = await panel.request('logs.export', {})
      if (saved) exported = { text: t('exportLogsDone'), failed: false }
    } catch (error) {
      exported = { text: t('exportLogsFailed', { reason: reason(error) }), failed: true }
    }
    exporting = false
  }
</script>

<Section>
  <Card icon="application-outline" title={t('versionNumber', { version: __APP_VERSION__ })} note={status || t('updateSource')} live="status">
    {#snippet control()}
      {#if isFound}
        <button type="button" class="primary" onclick={() => panel.run('update.install', {})}>
          {t(update.canInstall ? 'button.install' : 'button.openPage')}
        </button>
      {/if}
      <button type="button" disabled={isWorking} onclick={() => panel.run('update.check', {})}>{t('checkUpdate')}</button>
    {/snippet}
    {#if isFound && update.notes}
      <Wide><p>{update.notes}</p></Wide>
    {:else if update.state === 'downloading' || update.state === 'installing'}
      <Wide><Progress percent={update.percent ?? 100} /></Wide>
    {/if}
  </Card>
  <Card
    icon="update"
    title={t('updateMode')}
    note={[t(`updateNote.${mode}`), !update.canInstall && t('updatePortable')].filter(Boolean).join('\n')}
  >
    {#snippet control()}
      <Pick
        list
        label={t('updateMode')}
        options={modes.map((value) => ({ value, label: t(`updateMode.${value}`) }))}
        value={mode}
        onchange={(updateMode) => panel.updateSettings({ updateMode })}
      />
    {/snippet}
  </Card>
  <Card icon="flask-outline" title={t('betaUpdates')} note={t('betaUpdatesNote')}>
    {#snippet control()}
      <Toggle label={t('betaUpdates')} checked={panel.settings.betaUpdates} onchange={(betaUpdates) => panel.updateSettings({ betaUpdates })} />
    {/snippet}
  </Card>
  <Card icon="school-outline" title={t('tour')}>
    {#snippet control()}<button type="button" onclick={ontour}>{t('tourReplay')}</button>{/snippet}
  </Card>
</Section>
<Section title={t('diagnostics')}>
  <Card icon="folder-open-outline" title={t('logs')} note={opening || t('logsNote')} bad={opening !== ''} live={opening ? 'alert' : undefined}>
    {#snippet control()}<button type="button" onclick={openLogs}>{t('openLogs')}</button>{/snippet}
  </Card>
  <Card icon="content-save-outline" title={t('exportLogs')} note={t('exportLogsNote')}>
    {#snippet control()}<button type="button" disabled={exporting} onclick={exportLogs}>{t('exportLogsButton')}</button>{/snippet}
    {#if exported}<Row title={exported.text} live={exported.failed ? 'alert' : 'status'} />{/if}
  </Card>
  <Card icon="pulse" title={t('logUsage')} note={t('logUsageNote')}>
    {#snippet control()}
      <Toggle label={t('logUsage')} checked={panel.settings.logUsage} onchange={(logUsage) => panel.updateSettings({ logUsage })} />
    {/snippet}
  </Card>
</Section>

<style>
  p {
    margin: 0;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
