<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import TextInput from '../base/TextInput.svelte'
  import Section from './Section.svelte'
  import SourcePicker from './SourcePicker.svelte'

  let { editor }: { editor: Editor } = $props()

  const { host } = $derived(editor)
  /** 不能接收來源的群組，推桿都由插件自動列出。 */
  const groups = $derived(
    host
      .data()
      .groupOrder.map((id) => host.data().groups[id])
      .filter((group) => group.online && group.availability !== 'absent' && group.routable),
  )

  let chosen = $state<string | null>(null)
  let source = $state<string | null>(null)
  let name = $state('')

  const group = $derived(
    groups.find(({ id }) => id === chosen) ?? groups.find(({ id }) => id === host.shownGroup()) ?? groups[0],
  )
  /** 沒有取名時，加入後會顯示的名稱。 */
  const defaultName = $derived.by(() => {
    const picked = host.data().sources.find(({ id }) => id === source)
    return picked ? host.say(picked.name) : ''
  })

  function chooseGroup(id: string) {
    chosen = id
    // 每個群組已有的推桿不同，所以重新選來源
    source = null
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
    <SourcePicker {editor} {group} {source} onchange={(to) => (source = to)} />
  </Section>
  <Section title={t('chooseName')}>
    <TextInput label={t('chooseName')} value={name} placeholder={defaultName || t('optional')} oninput={(to) => (name = to)} />
  </Section>
  <div class="buttons">
    <button
      type="button"
      class="primary"
      disabled={!source}
      onclick={() => void editor.addFader(group.id, source!, name)}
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
