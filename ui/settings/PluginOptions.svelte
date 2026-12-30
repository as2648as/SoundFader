<script lang="ts">
  import Dialog from '../components/base/Dialog.svelte'
  import SettingFields from '../components/SettingFields.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { FieldGroup, Plugin, SettingValue } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'

  let { panel, plugin }: { panel: Panel; plugin: Plugin } = $props()

  type Values = Record<string, SettingValue>

  const { say } = $derived(panel)
  const inline = $derived(plugin.settings.filter((group) => group.button === null))
  const dialogs = $derived(plugin.settings.filter((group) => group.button !== null))

  /** 全部設定目前的值；有些設定依別組的值才列出來。 */
  const values: Values = $derived(Object.fromEntries(plugin.settings.flatMap(({ fields }) => fields.map(({ id, value }) => [id, value]))))

  /** 正在填寫的對話框，以及改過還沒套用的值。 */
  let editing = $state.raw<FieldGroup | null>(null)
  let draft = $state.raw<Values>({})
  let failure = $state('')
  /** 被拒絕時重新建立控制項，才會回到原本的值。 */
  let attempt = $state(0)
  const formId = $props.id()

  function edit(group: FieldGroup | null) {
    editing = group
    draft = {}
    failure = ''
  }

  /** 插件接受時回傳 true。 */
  async function send(work: () => ReturnType<typeof panel.request<'plugin.configure'>>): Promise<boolean> {
    failure = ''
    try {
      const result = await work()
      if (result.status === 'done') return true
      failure = result.reason ? say(result.reason) : t('plugin.refused')
    } catch {
      failure = t('settingFailed')
    }
    return false
  }

  const configure = (values: Values) => send(() => panel.request('plugin.configure', { id: plugin.id, values }))

  async function change(values: Values) {
    if (!(await configure(values))) attempt++
  }

  async function apply(event: SubmitEvent) {
    event.preventDefault()
    if (await configure(draft)) edit(null)
  }
</script>

{#if plugin.settings.length > 0 || plugin.window}
  <h3>{t('options')}</h3>
  {#key attempt}
    {#each inline as group, index (index)}
      {#if group.title}<h4>{say(group.title)}</h4>{/if}
      <SettingFields fields={group.fields} {values} {say} onchange={(id, value) => change({ [id]: value })} />
    {/each}
  {/key}
  {#if failure && !editing}<small class="note failed" role="alert">{failure}</small>{/if}
  {#if dialogs.length > 0 || plugin.window}
    <div class="actions">
      {#each dialogs as group, index (index)}
        <button type="button" aria-haspopup="dialog" onclick={() => edit(group)}>{say(group.button!)}</button>
      {/each}
      {#if plugin.window}
        <button type="button" onclick={() => send(() => panel.request('plugin.window', { id: plugin.id }))}>
          {t('openPluginWindow')}
        </button>
      {/if}
    </div>
  {/if}
{/if}

{#if editing}
  <Dialog title={say(editing.title ?? editing.button!)} onclose={() => edit(null)}>
    <form id={formId} class="fields" novalidate onsubmit={apply}>
      <SettingFields
        fields={editing.fields}
        values={{ ...values, ...draft }}
        {say}
        onchange={(id, value) => (draft = { ...draft, [id]: value })}
      />
    </form>
    {#if failure}<small class="failed" role="alert">{failure}</small>{/if}
    {#snippet actions()}
      <button type="button" onclick={() => edit(null)}>{t('cancel')}</button>
      <button type="submit" form={formId} class="primary">{t('apply')}</button>
    {/snippet}
  </Dialog>
{/if}

<style>
  h4 {
    margin: 14px 0 0;
    color: var(--dim);
    font-size: 12px;
    font-weight: 400;
  }

  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 8px;
  }

  .failed {
    color: var(--warn);
  }

  .fields {
    --field-line: transparent;
  }

  .fields :global(small) {
    margin-top: 3px;
  }
</style>
