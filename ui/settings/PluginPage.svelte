<script lang="ts">
  import { t, type MessageKey } from '../i18n/index.svelte.ts'
  import { hasDevice, MODULES, type Plugin } from '../state/api.ts'
  import { hiddenItems } from '../state/hidden.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import EnableDialog from './EnableDialog.svelte'
  import HiddenList from './HiddenList.svelte'
  import InfoCard from './InfoCard.svelte'
  import Card from './parts/Card.svelte'
  import Fields from './parts/Fields.svelte'
  import Row from './parts/Row.svelte'
  import Section from './parts/Section.svelte'
  import Toggle from './parts/Toggle.svelte'
  import PluginOptions from './PluginOptions.svelte'
  import Problem from './Problem.svelte'

  let { panel, plugin }: { panel: Panel; plugin: Plugin } = $props()

  const STATES = {
    disabled: 'pluginDisabled',
    starting: 'pluginStarting',
    connected: 'pluginConnected',
    offline: 'pluginOffline',
    restarting: 'pluginRestarting',
    failed: 'plugin.failed',
    incompatible: 'plugin.incompatible',
  } satisfies Record<Exclude<Plugin['state'], 'active'>, MessageKey>
  /** 不會自己恢復的狀態，要說明怎麼處理。 */
  const BROKEN = {
    failed: 'plugin.failed.body',
    incompatible: 'plugin.incompatible.body',
  } satisfies Partial<Record<Plugin['state'], MessageKey>>
  /** 不在這一頁選的能力，說明在哪裡。 */
  const ELSEWHERE = { layouts: 'onLayoutsPage', styles: 'onStylesPage' } as const

  const { say } = $derived(panel)
  const name = $derived(say(plugin.name))
  /** 裝置的狀態；沒有要連線的軟體時沒有。 */
  const phase = $derived(!plugin.enabled || plugin.state === 'active' || !hasDevice(plugin) ? 'disabled' : plugin.state)
  const help = $derived(
    phase in BROKEN ? t(BROKEN[phase as keyof typeof BROKEN]) : plugin.reason ? say(plugin.reason) : undefined,
  )
  const elsewhere = $derived((['layouts', 'styles'] as const).filter((ability) => plugin.provides.includes(ability)))
  const widgets = $derived(panel.widgetsOf(plugin.id))
  const status = $derived(plugin.info.filter((section) => section.title === null))
  const lists = $derived(plugin.info.filter((section) => section.title !== null))
  /** 收合時看得到的狀態。 */
  const summary = $derived.by(() => {
    const value = plugin.summary?.value ?? status[0]?.rows[0]?.value
    return value === undefined ? '' : say(value)
  })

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

<div data-plugin={plugin.id}>
  <Section>
    <Card icon="power" title={t('enable')} note={plugin.builtin ? undefined : t('externalNote')}>
      {#snippet control()}<Toggle waits label={t('enable')} checked={plugin.enabled} onchange={enable} />{/snippet}
    </Card>
    {#if phase in BROKEN}
      <Card icon="alert" title={t(STATES[phase], { plugin: name })} note={help} bad live="status">
        {#snippet control()}
          <button type="button" onclick={() => panel.run('plugin.restart', { id: plugin.id })}>{t('button.restart')}</button>
        {/snippet}
      </Card>
    {:else if phase !== 'connected' && phase !== 'disabled'}
      <Card icon="alert" title={t(STATES[phase], { plugin: name })} note={help} bad live="status" />
    {/if}
    {#each MODULES as ability (ability)}<Problem {panel} {plugin} {ability} />{/each}
    {#if plugin.enabled && plugin.refused}
      <Card icon="alert" title={t('settingsNotUsed', { reason: say(plugin.refused) })} />
    {/if}
    {#if elsewhere.length > 0}
      <Card
        icon="puzzle-outline"
        title={elsewhere.map((ability) => t(`ability.${ability}`)).join(' · ')}
        note={elsewhere.map((ability) => t(ELSEWHERE[ability])).join('\n')}
      />
    {/if}
    {#if plugin.enabled}<PluginOptions {panel} {plugin} />{/if}
  </Section>
  <!-- 有摘要時，第一張卡片用摘要的名稱，所以另外寫這一段是什麼 -->
  <Section title={plugin.enabled && plugin.summary ? t('status') : undefined}>
    {#if plugin.enabled}
      {#if status.length > 0}
        <InfoCard icon="pulse" title={plugin.summary ? say(plugin.summary.name) : t('status')} {summary} sections={status} {say} />
      {/if}
      {#each lists as section, index (index)}
        <InfoCard icon="format-list-bulleted" title={say(section.title!)} summary={t('count', { count: section.rows.length })} sections={[section]} {say} />
      {/each}
      {#if widgets.length > 0}
        <Card icon="dock-bottom" title={t('statusBarWidgets')}>
          {#each widgets as widget (widget.id)}
            <Row title={widget.name}>
              <Toggle label={widget.name} checked={widget.shown} onchange={(on) => panel.setWidgetShown(widget.id, on)} />
            </Row>
            {#if widget.shown && 'module' in widget}
              {const { module } = $derived(widget)}
              <Fields
                fields={module.options}
                values={panel.widgetOptionsOf(module)}
                {say}
                onpreview={(id, value) => panel.previewWidgetOption(module, id, value)}
                onchange={(id, value) => panel.setWidgetOption(module, id, value)}
              />
            {/if}
          {/each}
        </Card>
      {/if}
    {/if}
    <HiddenList items={hiddenItems(panel, plugin.id)} />
    {#if !plugin.builtin}
      <Card icon="trash-can-outline" title={t('removeTitle')} note={failure || undefined} bad live={failure ? 'alert' : undefined}>
        {#snippet control()}<button type="button" onclick={remove}>{t('remove')}</button>{/snippet}
      </Card>
    {/if}
  </Section>
</div>

{#if asking}
  <EnableDialog {plugin} {name} onagree={agree} onclose={() => (asking = false)} />
{/if}
