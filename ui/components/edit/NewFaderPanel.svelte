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
  let routes = $state.raw<Route[]>([])
  let name = $state('')

  const group = $derived(
    groups.find(({ id }) => id === chosen) ?? groups.find(({ id }) => id === host.shownGroup()) ?? groups[0],
  )
  /** 沒有取名時，加入後會顯示的名稱。 */
  const names = $derived(
    host
      .data()
      .sources.flatMap(({ id, name, channels }) => {
        const route = routes.find((route) => route.source === id)
        if (!route) return []
        const source = host.say(name)
        const suffix = channelSuffix(channels.map((channel) => channel.id), route.channels)
        return suffix ? t('name.channels', { source, channels: suffix }) : source
      })
      .join(' + '),
  )

  function chooseGroup(id: string) {
    chosen = id
    // 每個群組的聲道與已有的推桿都不同，所以重新選來源
    routes = []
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
    <SourcePicker {editor} {group} {routes} onchange={(to) => (routes = to)} />
  </Section>
  <Section title={t('chooseName')}>
    <TextInput label={t('chooseName')} value={name} placeholder={names || t('optional')} oninput={(to) => (name = to)} />
  </Section>
  <div class="buttons">
    <button
      type="button"
      class="primary"
      disabled={routes.length === 0}
      onclick={() => void editor.addFader(group.id, routes, name)}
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
