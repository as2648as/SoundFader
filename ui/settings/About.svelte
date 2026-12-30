<script lang="ts">
  import Field from '../components/base/Field.svelte'
  import SelectField from '../components/base/SelectField.svelte'
  import SwitchRow from '../components/base/SwitchRow.svelte'
  import Progress from '../components/Progress.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { UpdateMode } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'

  let { panel, ontour }: { panel: Panel; ontour: () => void } = $props()

  const update = $derived(panel.snapshot.update)
  const isWorking = $derived(['checking', 'downloading', 'installing'].includes(update.state))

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
</script>

<Field label="SoundFader" group>
  <span class="version">
    {t('version')} {__APP_VERSION__}
    <button type="button" disabled={isWorking} onclick={() => panel.run('update.check', {})}>{t('checkUpdate')}</button>
  </span>
</Field>
<div class="result" role="status">
  {#if status}<p>{status}</p>{/if}
  {#if update.state === 'downloading' || update.state === 'installing'}
    <Progress percent={update.percent ?? 100} />
  {/if}
  {#if update.state === 'available' || update.state === 'ready'}
    {#if update.notes}<p class="notes">{update.notes}</p>{/if}
    <button type="button" class="primary" onclick={() => panel.run('update.install', {})}>
      {t(update.canInstall ? 'button.install' : 'button.openPage')}
    </button>
  {/if}
</div>
<SelectField
  label={t('updateMode')}
  options={modes.map((value) => ({ value, label: t(`updateMode.${value}`) }))}
  value={mode}
  onchange={(updateMode) => panel.updateSettings({ updateMode })}
/>
<small class="note">{t(`updateNote.${mode}`)}{#if !update.canInstall}<br />{t('updatePortable')}{/if}</small>
<SwitchRow
  label={t('betaUpdates')}
  checked={panel.settings.betaUpdates}
  onchange={(betaUpdates) => panel.updateSettings({ betaUpdates })}
/>
<small class="note">{t('betaUpdatesNote')}</small>
<small class="note">{t('updateSource')}</small>
<div class="tour">
  <Field label={t('tour')} group>
    <button type="button" onclick={ontour}>{t('tourReplay')}</button>
  </Field>
</div>

<style>
  .version {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: flex-end;
    gap: 6px 12px;
  }

  .result:not(:empty) {
    display: grid;
    justify-items: start;
    gap: 8px;
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
    font-size: 13px;
  }

  .result > :global(.progress) {
    width: 100%;
  }

  p {
    margin: 0;
  }

  /* 和版本、更新方式之間的間隔相同 */
  .tour {
    margin-top: 20px;
    border-top: 1px solid var(--line);
  }

  .notes {
    color: var(--dim);
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
