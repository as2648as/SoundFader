<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import AddPlugin from '../settings/AddPlugin.svelte'
  import EnableDialog from '../settings/EnableDialog.svelte'
  import LampDot from '../components/LampDot.svelte'
  import { hasDevice, type Plugin } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { Readiness, Setup } from '../state/setup.svelte.ts'
  import type { LampView } from '../state/view.ts'

  let { panel, setup }: { panel: Panel; setup: Setup } = $props()

  const LAMPS: Record<Readiness, LampView['state']> = {
    ready: 'ok',
    waiting: 'waiting',
    unavailable: 'offline',
    disabled: 'offline',
  }
  const BROKEN: Plugin['state'][] = ['unresponsive', 'failed', 'incompatible']

  /** 等使用者同意啟用的外部插件。 */
  let askingFor = $state<string | null>(null)
  const asking = $derived(setup.plugins.find(({ id }) => id === askingFor))

  const nameOf = (plugin: Plugin) => panel.say(plugin.name)

  function statusOf(plugin: Plugin): string {
    const readiness = setup.readiness(plugin)
    if (readiness === 'disabled') return t(plugin.builtin ? 'pluginDisabled' : 'setupExternal')
    if (!hasDevice(plugin)) return ''
    if (readiness === 'waiting') return t('setupDetecting')
    if (readiness === 'ready') {
      const detail = !setup.needsPicking(plugin) ? t('setupAutomatic') : plugin.software && panel.say(plugin.software)
      return detail ? t('setupConnected', { detail }) : t('pluginConnected')
    }
    if (plugin.state === 'unresponsive' || plugin.state === 'failed' || plugin.state === 'incompatible') {
      return t(`plugin.${plugin.state}`, { plugin: nameOf(plugin) })
    }
    // 插件知道原因時比較清楚，例如程式開著但沒有回應
    return plugin.reason ? panel.say(plugin.reason) : t('setupNotFound', { name: nameOf(plugin) })
  }

  const isOn = (plugin: Plugin) => (hasDevice(plugin) ? setup.chosen.includes(plugin) : plugin.enabled)

  function choose(plugin: Plugin, on: boolean) {
    if (on && !plugin.enabled) {
      if (!plugin.builtin) return void (askingFor = plugin.id)
      panel.run('plugin.enable', { id: plugin.id })
    }
    // 只有排法或樣式的插件不影響控制哪個軟體，直接啟用或停用
    if (hasDevice(plugin)) setup.choose(plugin.id, on)
    else if (!on) panel.run('plugin.disable', { id: plugin.id })
  }

  function agree({ id }: Plugin) {
    panel.run('plugin.enable', { id })
    setup.choose(id, true)
    askingFor = null
  }
</script>

<div class="plugins">
  {#each setup.plugins as plugin (plugin.id)}
    {const status = $derived(statusOf(plugin))}
    <div class="row">
      <label data-plugin={plugin.id}>
        <span class="text">
          <span>{nameOf(plugin)} <span class="kind">{t(plugin.builtin ? 'builtin' : 'external')}</span></span>
          {#if status}
            <span class="status" id="setup-{plugin.id}">
              <span class="lamp"><LampDot state={LAMPS[setup.readiness(plugin)]} /></span>
              {status}
            </span>
          {/if}
        </span>
        <input
          type="checkbox"
          aria-label={nameOf(plugin)}
          aria-describedby={status ? `setup-${plugin.id}` : undefined}
          checked={isOn(plugin)}
          onchange={(event) => {
            const on = event.currentTarget.checked
            // 外部插件要先同意，勾選要等同意後才改變
            event.currentTarget.checked = isOn(plugin)
            choose(plugin, on)
          }}
        />
      </label>
      {#if plugin.enabled && BROKEN.includes(plugin.state)}
        <button type="button" onclick={() => panel.run('plugin.restart', { id: plugin.id })}>{t('button.restart')}</button>
      {/if}
    </div>
  {/each}
</div>
<div class="add"><AddPlugin {panel} compact onadded={() => {}} /></div>

{#if asking}
  <EnableDialog plugin={asking} name={nameOf(asking)} onagree={() => agree(asking)} onclose={() => (askingFor = null)} />
{/if}

<style>
  .plugins {
    margin-top: 14px;
  }

  .row {
    border-bottom: 1px solid var(--line);

    button {
      margin-bottom: 12px;
    }
  }

  label {
    display: flex;
    justify-content: space-between;
    gap: 20px;
    padding: 12px 0;
    cursor: pointer;
  }

  .text {
    min-width: 0;
  }

  .kind {
    margin-left: 2px;
    color: var(--dim);
    font-size: 12px;
  }

  .status {
    display: flex;
    gap: 7px;
    margin-top: 4px;
    color: var(--dim);
    font-size: 13px;
  }

  /* 文字有兩行時，燈號對齊第一行 */
  .lamp {
    display: grid;
    flex: none;
    place-items: center;
    height: 1.5em;
  }

  .add {
    margin-top: 12px;
  }
</style>
