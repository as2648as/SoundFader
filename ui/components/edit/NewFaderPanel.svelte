<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import { channelSuffix } from '../../layout/routes.ts'
  import type { Route } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import TextInput from '../base/TextInput.svelte'
  import Section from './Section.svelte'
  import SourcePicker from './SourcePicker.svelte'

  let { editor }: { editor: Editor } = $props()

  const { host } = $derived(editor)
  /** 有聲道的群組才能接收來源；其他的由插件自動列出推桿。 */
  const groups = $derived(
    host
      .data()
      .groupOrder.map((id) => host.data().groups[id])
      .filter((group) => group.online && group.availability !== 'absent' && group.channels.length > 0),
  )

  let chosen = $state<string | null>(null)
  let route = $state.raw<Route | null>(null)
  let name = $state('')

  const group = $derived(
    groups.find(({ id }) => id === chosen) ?? groups.find(({ id }) => id === host.shownGroup()) ?? groups[0],
  )
  /** 沒有取名時，加入後會顯示的名稱。 */
  const defaultName = $derived.by(() => {
    const picked = host.data().sources.find(({ id }) => id === route?.source)
    if (!route || !picked) return ''
    const source = host.say(picked.name)
    const suffix = channelSuffix(picked.channels.map(({ id }) => id), route.channels)
    return suffix ? t('name.channels', { source, channels: suffix }) : source
  })

  function chooseGroup(id: string) {
    chosen = id
    // 每個群組的聲道與已有的推桿都不同，所以重新選來源
    route = null
  }
</script>

{#if group}
  <Section title={t('chooseTarget')}>
    <div class="tiles">
      {#each groups as { id } (id)}
        <button type="button" aria-pressed={id === group.id} onclick={() => chooseGroup(id)}>
          {host.groupName(host.data().groups[id])}
        </button>
      {/each}
    </div>
  </Section>
  <Section title={t('chooseSource')} note={t('chooseSourceHint')}>
    <SourcePicker {editor} {group} {route} onchange={(to) => (route = to)} />
  </Section>
  <Section title={t('chooseName')}>
    <TextInput label={t('chooseName')} value={name} placeholder={defaultName || t('optional')} oninput={(to) => (name = to)} />
  </Section>
  <div class="buttons">
    <button
      type="button"
      class="primary"
      disabled={!route}
      onclick={() => void editor.addFader(group.id, route!, name)}
    >
      {t('add')}
    </button>
    <button type="button" onclick={() => editor.select(null)}>{t('cancel')}</button>
  </div>
{:else}
  <p>{t('noOutputToAdd')}</p>
{/if}

<style>
  .buttons {
    display: flex;
    gap: 6px;
    margin-top: 12px;
  }

  p {
    margin: 0;
    color: var(--dim);
  }
</style>
