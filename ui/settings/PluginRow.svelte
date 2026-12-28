<script lang="ts">
  import Field from '../components/base/Field.svelte'
  import { t, type MessageKey } from '../i18n/index.svelte.ts'
  import type { Plugin } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'

  interface Props {
    panel: Panel
    plugin: Plugin
    onenable: (on: boolean) => void
    onremove: () => void
  }

  let { panel, plugin, onenable, onremove }: Props = $props()

  const STATES = {
    disabled: 'pluginDisabled',
    starting: 'pluginStarting',
    connected: 'pluginConnected',
    offline: 'pluginOffline',
    restarting: 'pluginRestarting',
    unresponsive: 'plugin.unresponsive',
    failed: 'plugin.failed',
    incompatible: 'plugin.incompatible',
  } satisfies Record<Plugin['state'], MessageKey>
  /** 不會自己恢復的狀態，要說明怎麼處理。 */
  const BROKEN = {
    unresponsive: 'plugin.unresponsive.body',
    failed: 'plugin.failed.body',
    incompatible: 'plugin.incompatible.body',
  } satisfies Partial<Record<Plugin['state'], MessageKey>>

  const state = $derived(plugin.enabled ? plugin.state : 'disabled')
  const status = $derived(t(STATES[state], { plugin: plugin.name }))
  const help = $derived(
    state in BROKEN
      ? t(BROKEN[state as keyof typeof BROKEN])
      : state === 'offline' && plugin.reason
        ? panel.say(plugin.reason)
        : '',
  )
  const about = $derived([t(plugin.builtin ? 'builtin' : 'external'), plugin.version, status].filter(Boolean).join(' · '))
</script>

<div class="plugin" data-plugin={plugin.id}>
  <Field label={plugin.name} note={about} group>
    <span class="actions">
      {#if state in BROKEN}
        <button type="button" onclick={() => panel.run('plugin.restart', { id: plugin.id })}>{t('button.restart')}</button>
      {/if}
      <label>
        {t('enable')}
        <input
          type="checkbox"
          aria-label="{t('enable')} {plugin.name}"
          checked={plugin.enabled}
          onchange={(event) => {
            const on = event.currentTarget.checked
            // 外部插件要先同意，勾選要等核心回報才改變
            event.currentTarget.checked = plugin.enabled
            onenable(on)
          }}
        />
      </label>
      {#if !plugin.builtin}
        <button type="button" aria-label={t('removePlugin', { name: plugin.name })} onclick={onremove}>✕</button>
      {/if}
    </span>
  </Field>
  {#if help}<small class="note" role="status">{help}</small>{/if}
</div>

<style>
  .actions,
  label {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  input {
    width: 18px;
    height: 18px;
    min-height: 0;
    accent-color: var(--live);
  }
</style>
