<script lang="ts">
  import Dialog from '../components/base/Dialog.svelte'
  import Field from '../components/base/Field.svelte'
  import LayoutChoices from '../components/LayoutChoices.svelte'
  import { t, type MessageKey } from '../i18n/index.svelte.ts'
  import { hasDevice, type Plugin } from '../state/api.ts'
  import { hiddenItems } from '../state/hidden.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import { optionsOf } from '../layout/arranging.ts'
  import { abilitiesOf } from './abilities.ts'
  import HiddenList from './HiddenList.svelte'
  import InfoRows from './InfoRows.svelte'
  import PluginOptions from './PluginOptions.svelte'
  import StyleChoices from './StyleChoices.svelte'

  let { panel, plugin }: { panel: Panel; plugin: Plugin } = $props()

  const STATES = {
    disabled: 'pluginDisabled',
    starting: 'pluginStarting',
    connected: 'pluginConnected',
    offline: 'pluginOffline',
    restarting: 'pluginRestarting',
    unresponsive: 'plugin.unresponsive',
    failed: 'plugin.failed',
    incompatible: 'plugin.incompatible',
  } satisfies Record<Exclude<Plugin['state'], 'active'>, MessageKey>
  /** 不會自己恢復的狀態，要說明怎麼處理。 */
  const BROKEN = {
    unresponsive: 'plugin.unresponsive.body',
    failed: 'plugin.failed.body',
    incompatible: 'plugin.incompatible.body',
  } satisfies Partial<Record<Plugin['state'], MessageKey>>

  const { say } = $derived(panel)
  const name = $derived(say(plugin.name))
  /** 裝置的狀態；只有排法或樣式的插件沒有連線狀態。 */
  const phase = $derived(!plugin.enabled || plugin.state === 'active' || !hasDevice(plugin) ? 'disabled' : plugin.state)
  const about = $derived(
    [
      // 內建插件的版本和 SoundFader 相同，不必列出
      ...(plugin.builtin ? [t('builtin')] : [t('external'), plugin.version]),
      abilitiesOf(plugin),
      plugin.software && say(plugin.software),
    ]
      .filter(Boolean)
      .join(' · '),
  )
  const help = $derived(
    phase in BROKEN ? t(BROKEN[phase as keyof typeof BROKEN]) : plugin.reason ? say(plugin.reason) : '',
  )
  const layouts = $derived(panel.layoutsOf(plugin.id))
  const { layout } = $derived(panel)
  const styles = $derived(panel.stylesOf(plugin.id))
  const status = $derived(plugin.info.filter((section) => section.title === null))
  const lists = $derived(plugin.info.filter((section) => section.title !== null))

  let asking = $state(false)
  let failure = $state('')

  /** 外部插件能做的事和一般程式一樣，要先提醒才啟用。 */
  function enable(on: boolean) {
    if (on && !plugin.builtin) asking = true
    else panel.run(on ? 'plugin.enable' : 'plugin.disable', { id: plugin.id })
  }

  function agree() {
    panel.run('plugin.enable', { id: plugin.id })
    asking = false
  }

  async function remove() {
    // 移除後就沒有名稱可以查
    const removed = name
    failure = ''
    try {
      await panel.request('plugin.remove', { id: plugin.id })
    } catch {
      failure = t('removePluginFailed', { name: removed })
    }
  }
</script>

<div class="page" data-plugin={plugin.id}>
  <small class="about">{about}</small>
  <Field label={t('enable')}>
    <input
      type="checkbox"
      checked={plugin.enabled}
      onchange={(event) => {
        const on = event.currentTarget.checked
        // 外部插件要先同意，勾選要等核心回報才改變
        event.currentTarget.checked = plugin.enabled
        enable(on)
      }}
    />
  </Field>
  {#if phase !== 'connected' && phase !== 'disabled'}
    <div class="state" role="status">
      <p>{t(STATES[phase], { plugin: name })}{#if help}<small>{help}</small>{/if}</p>
      {#if phase in BROKEN}
        <button type="button" onclick={() => panel.run('plugin.restart', { id: plugin.id })}>{t('button.restart')}</button>
      {/if}
    </div>
  {/if}
  {#each ['layouts', 'styles'] as const as ability (ability)}
    {const problem = $derived(plugin[ability]?.problem)}
    {#if problem}
      <div class="state" role="status">
        <p>{t(`${ability}.failed`, { plugin: name })}<small>{t(`module.failed.${problem}`)}</small></p>
        <button type="button" onclick={() => panel.run('plugin.restart', { id: plugin.id })}>{t('button.restart')}</button>
      </div>
    {/if}
  {/each}
  {#if plugin.enabled}
    {#if plugin.refused}
      <small class="note failed">{t('settingsNotUsed', { reason: say(plugin.refused) })}</small>
    {/if}
    {#if status.length > 0}
      <h3>{t('status')}</h3>
      {#each status as section, index (index)}<InfoRows {section} {say} />{/each}
    {/if}
    <PluginOptions {panel} {plugin} />
    {#if layouts.length > 0}
      <h3>{t('overviewLayout')}</h3>
      <LayoutChoices
        {layouts}
        {layout}
        options={optionsOf(layout, panel.settings.layoutOptions[layout.id])}
        onlayout={panel.chooseLayout}
        onoption={panel.setLayoutOption}
      />
    {/if}
    {#if styles.length > 0}<StyleChoices {panel} {styles} />{/if}
  {/if}
  <HiddenList items={hiddenItems(panel, plugin.id)} />
  {#if plugin.enabled}
    {#each lists as section, index (index)}
      <h3>{say(section.title!)}</h3>
      <InfoRows {section} {say} />
    {/each}
  {/if}
  {#if !plugin.builtin}
    <button type="button" class="remove" onclick={remove}>{t('remove')}</button>
    {#if failure}<small class="note failed" role="alert">{failure}</small>{/if}
    <small class="note">{t('externalNote')}</small>
  {/if}
</div>

{#if asking}
  <Dialog title={t('confirmEnableTitle', { name })} onclose={() => (asking = false)}>
    {#if hasDevice(plugin)}<p>{t('confirmEnableNote')}</p>{/if}
    {#if plugin.layouts}<p>{t('confirmEnableLayouts')}</p>{/if}
    {#if plugin.styles}<p>{t('confirmEnableStyles')}</p>{/if}
    <p>{t('confirmEnableTrust')}</p>
    {#snippet actions()}
      <!-- 預設停在取消，誤按 Enter 才不會啟用 -->
      <!-- svelte-ignore a11y_autofocus -->
      <button type="button" autofocus onclick={() => (asking = false)}>{t('cancel')}</button>
      <button type="button" class="primary" onclick={agree}>{t('confirmEnable')}</button>
    {/snippet}
  </Dialog>
{/if}

<style>
  .about {
    display: block;
    margin: -8px 0 10px;
    color: var(--dim);
    font-size: 12px;
  }

  input {
    display: block;
    width: 18px;
    height: 18px;
    min-height: 0;
    accent-color: var(--live);
  }

  p {
    margin: 0;

    + p {
      margin-top: 8px;
    }
  }

  .state {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 20px;
    margin-top: 12px;

    small {
      display: block;
      color: var(--dim);
      font-size: 12px;
    }

    button {
      flex: none;
    }
  }

  .remove {
    margin-top: 24px;
  }

  .failed {
    color: var(--warn);
  }
</style>
