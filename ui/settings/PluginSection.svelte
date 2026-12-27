<script lang="ts">
  import Dialog from '../components/base/Dialog.svelte'
  import { t, type MessageKey } from '../i18n/index.svelte.ts'
  import { ApiError, type ErrorCode, type Plugin } from '../state/api.ts'
  import { hiddenItems } from '../state/hidden.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import HiddenList from './HiddenList.svelte'
  import PluginRow from './PluginRow.svelte'

  let { panel }: { panel: Panel } = $props()

  /** 沒列出的原因只顯示「無法加入」。 */
  const REASONS: Partial<Record<ErrorCode, MessageKey>> = {
    invalidParams: 'addPluginInvalid',
    unsupported: 'addPluginIncompatible',
    conflict: 'addPluginInUse',
  }

  const plugins = $derived(
    Object.values(panel.snapshot.plugins).sort((a, b) => Number(b.builtin) - Number(a.builtin)),
  )
  /** 等使用者同意啟用的外部插件。 */
  let asking = $state.raw<Plugin | null>(null)
  let busy = $state(false)
  let failure = $state('')

  /** 外部插件能做的事和一般程式一樣，要先提醒才啟用。 */
  function enable(plugin: Plugin, on: boolean) {
    if (on && !plugin.builtin) asking = plugin
    else panel.run(on ? 'plugin.enable' : 'plugin.disable', { id: plugin.id })
  }

  function agree() {
    if (asking) panel.run('plugin.enable', { id: asking.id })
    asking = null
  }

  async function add() {
    busy = true
    failure = ''
    try {
      await panel.request('plugin.add', {})
    } catch (error) {
      failure = t((error instanceof ApiError && REASONS[error.code]) || 'addPluginFailed')
    }
    busy = false
  }

  async function remove({ id, name }: Plugin) {
    failure = ''
    try {
      await panel.request('plugin.remove', { id })
    } catch {
      failure = t('removePluginFailed', { name })
    }
  }
</script>

<h3>{t('plugins')}</h3>
{#each plugins as plugin (plugin.id)}
  <PluginRow {panel} {plugin} onenable={(on) => enable(plugin, on)} onremove={() => remove(plugin)} />
  <HiddenList items={hiddenItems(panel, plugin.id)} />
{/each}
<button type="button" class="add" disabled={busy} onclick={add}>{t('addPlugin')}</button>
{#if failure}<small class="note failed" role="alert">{failure}</small>{/if}
<small class="note">{t('externalNote')}</small>

{#if asking}
  <Dialog title={t('confirmEnableTitle', { name: asking.name })} onclose={() => (asking = null)}>
    <p>{t('confirmEnableNote')}</p>
    {#snippet actions()}
      <!-- 預設停在取消，誤按 Enter 才不會啟用 -->
      <!-- svelte-ignore a11y_autofocus -->
      <button type="button" autofocus onclick={() => (asking = null)}>{t('cancel')}</button>
      <button type="button" class="primary" onclick={agree}>{t('confirmEnable')}</button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .add {
    margin-top: 12px;
  }

  .failed {
    color: var(--warn);
  }

  p {
    margin: 0;
  }
</style>
