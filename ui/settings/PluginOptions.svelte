<!-- 插件宣告的設定；外觀和其他頁相同，作者只寫名稱、說明與種類 -->
<script lang="ts">
  import Dialog from '../components/base/Dialog.svelte'
  import SettingFields from '../components/SettingFields.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { shownOptions } from '../layout/arranging.ts'
  import { partsOf } from '../layout/split.ts'
  import type { Field, OptionShape, Plugin, Say, SettingValue } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import Card from './parts/Card.svelte'
  import Fields from './parts/Fields.svelte'
  import Row from './parts/Row.svelte'

  let { panel, plugin }: { panel: Panel; plugin: Plugin } = $props()

  type Values = Record<string, SettingValue>
  /** 對話框裡的一組設定。 */
  interface Form {
    title: Say
    fields: readonly OptionShape[]
  }
  type Split = Extract<Field, { type: 'split' }>

  const { say } = $derived(panel)

  const isSplit = (field: Field): field is Split => field.type === 'split'
  const isPlain = (field: Field): field is Exclude<Field, Split> => field.type !== 'split'

  /** 全部設定目前的值；有些設定依別組的值才列出來。 */
  const values: Values = $derived(Object.fromEntries(plugin.settings.flatMap(({ fields }) => fields.map(({ id, value }) => [id, value]))))

  /** 切分合成一張可以展開的卡片，其他的各自一張。 */
  const splits = $derived(plugin.settings.flatMap(({ fields }) => fields.filter(isSplit)))
  const isSplitByUser = $derived(splits.some(({ id }) => values[id] !== ''))
  const splitCount = $derived(
    splits.flatMap(({ id, size, auto }) => partsOf(size, auto, String(values[id])).filter(({ by }) => by !== 'unused')).length,
  )

  function valueOf(field: OptionShape): string {
    const value = values[field.id]
    if (field.type === 'switch') return t(value ? 'on' : 'off')
    if (field.type === 'choice') return say(field.items.find(({ id }) => id === value)?.name ?? String(value))
    if (field.type !== 'number') return String(value)
    if (value === 'auto' && field.auto) return say(field.auto)
    return field.unit ? `${value} ${say(field.unit)}` : String(value)
  }
  /** 要按按鈕才能改的，先列出目前的值。 */
  const summaryOf = (fields: readonly OptionShape[]) =>
    shownOptions(fields, values)
      .map((field) => `${say(field.name)} ${valueOf(field)}`)
      .join(t('listSeparator'))

  /** 正在填寫的對話框，以及改過還沒套用的值。 */
  let editing = $state.raw<Form | null>(null)
  let draft = $state.raw<Values>({})
  let failure = $state('')
  /** 被拒絕時重新建立控制項，才會回到原本的值。 */
  let attempt = $state(0)
  const formId = $props.id()

  function edit(group: Form | null) {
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

{#if failure && !editing}<Card icon="alert" title={failure} live="alert" />{/if}
{#each plugin.settings as group, index (index)}
  {const title = $derived(group.title === null ? null : say(group.title))}
  {const fields = $derived(group.fields.filter(isPlain))}
  {#if fields.length === 0}
    <!-- 只有切分的列在下面 -->
  {:else if group.button !== null}
    <Card title={title ?? say(group.button)} note={summaryOf(fields)}>
      {#snippet control()}
        <button type="button" aria-haspopup="dialog" aria-label="{title ?? ''} {say(group.button!)}" onclick={() => edit({ title: group.title ?? group.button!, fields })}>{say(group.button!)}</button>
      {/snippet}
    </Card>
  {:else}
    {#key attempt}
      {#if title === null}
        <Fields cards {fields} {values} {say} onchange={(id, value) => change({ [id]: value })} />
      {:else}
        <Card {title}><Fields {fields} {values} {say} onchange={(id, value) => change({ [id]: value })} /></Card>
      {/if}
    {/key}
  {/if}
{/each}
{#if splits.length > 0}
  <Card icon="call-split" title={t('split')} note={t('splitNote')} summary={t('count', { count: splitCount })}>
    {#key attempt}<Fields fields={splits} {values} {say} onchange={(id, value) => change({ [id]: value })} />{/key}
    <Row title={t('splitAgain')} note={t('splitAgainNote')} disabled={!isSplitByUser}>
      <button type="button" aria-label={t('splitAgain')} onclick={() => change(Object.fromEntries(splits.map(({ id }) => [id, ''])))}>
        {t('splitDetect')}
      </button>
    </Row>
  </Card>
{/if}
{#if plugin.window}
  <Card title={t('pluginWindow')}>
    {#snippet control()}
      <button
        type="button"
        aria-label="{t('pluginWindow')} {t('open')}"
        onclick={() => send(() => panel.request('plugin.window', { id: plugin.id }))}
      >
        {t('open')}
      </button>
    {/snippet}
  </Card>
{/if}

{#if editing}
  <Dialog title={say(editing.title)} onclose={() => edit(null)}>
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
