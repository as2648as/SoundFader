<script lang="ts">
  import Field from '../components/base/Field.svelte'
  import Segmented from '../components/base/Segmented.svelte'
  import StatusLamp from '../components/StatusLamp.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { Plugin } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import { hiddenItems } from '../state/hidden.ts'
  import HiddenList from './HiddenList.svelte'
  import PluginRow from './PluginRow.svelte'

  let { panel }: { panel: Panel } = $props()

  const plugins = $derived(Object.values(panel.snapshot.plugins))
  /** 會提供取樣率的軟體另外列出詳細資訊。 */
  const engines = $derived(
    panel.lamps.flatMap((lamp) => {
      const plugin = panel.snapshot.plugins[lamp.id]
      return plugin.sampleRate || plugin.bufferSize ? [{ plugin, lamp }] : []
    }),
  )

  function engineRows({ state, sampleRate, bufferSize }: Plugin): [string, string][] {
    const live = state === 'connected'
    const latency = sampleRate && bufferSize ? ((bufferSize / sampleRate) * 1000).toFixed(1) : null
    return [
      [t('sampleRate'), live && sampleRate ? `${sampleRate / 1000} kHz` : '—'],
      [t('buffer'), live && bufferSize ? `${bufferSize} samples` : '—'],
      [t('bufferLatency'), live && latency ? t('latencyValue', { ms: latency }) : '—'],
    ]
  }

  const groupsOf = (plugin: Plugin) =>
    panel.snapshot.groupOrder.map((id) => panel.snapshot.groups[id]).filter((group) => group?.plugin === plugin.id)
</script>

{#each engines as { plugin, lamp } (lamp.id)}
  <div class="lamp"><StatusLamp {lamp} /></div>
  {#each engineRows(plugin) as [label, value] (label)}<Field {label} group>{value}</Field>{/each}
  <small class="note">{t('bufferLatencyNote')}</small>
  <h3>{t('outputDevices')}</h3>
  {#each groupsOf(plugin) as group (group.id)}
    <Field label={panel.nameOfGroup(group)} group>
      {t(group.online && group.availability !== 'absent' ? 'running' : 'notConnected')}
    </Field>
  {/each}
{/each}

<!-- AI 與外部連線的權限放在這裡，由 AI 連接提供 -->

<h3>{t('plugins')}</h3>
{#each plugins as plugin (plugin.id)}
  <PluginRow {panel} {plugin} />
  <HiddenList items={hiddenItems(panel, plugin.id)} />
{/each}

<h3>{t('showEngineInfo')}</h3>
<Segmented
  label={t('showEngineInfo')}
  options={[
    { value: 'off', label: t('engineInfoOff') },
    { value: 'statusBar', label: t('engineInfoStatusBar') },
    { value: 'group', label: t('engineInfoGroup') },
  ]}
  value={panel.settings.engineInfo}
  onchange={(engineInfo) => panel.updateSettings({ engineInfo })}
/>

<style>
  .lamp {
    margin-bottom: 6px;
    color: var(--dim);
    font-size: 12px;
  }
</style>
