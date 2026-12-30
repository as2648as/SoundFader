<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Group } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { masterOf } from '../../state/master.ts'
  import SwitchRow from '../base/SwitchRow.svelte'
  import TextInput from '../base/TextInput.svelte'
  import LockField from './LockField.svelte'
  import NameField from './NameField.svelte'
  import Section from './Section.svelte'
  import StyleField from './StyleField.svelte'
  import TitleFields from './TitleFields.svelte'

  let { editor, group }: { editor: Editor; group: Group } = $props()

  /** 不是每個群組都有總推桿。 */
  const master = $derived(masterOf(editor.host.data().faders, group))
  const original = $derived(editor.host.say(group.defaultName))

  function rename(text: string) {
    const name = text.trim()
    void editor.updateGroup(group.id, { name: name === original ? null : name || null })
  }
</script>

{#if master}<NameField {editor} fader={master} title={t('masterName')} />{/if}
<Section title={t('outputName')}>
  <TextInput label={t('outputName')} value={group.name ?? original} placeholder={original} oninput={rename} />
</Section>
{#if master}
  <TitleFields {editor} fader={master} />
  <StyleField {editor} fader={master} />
{/if}
<Section title={t('visibility')}>
  <SwitchRow
    label={t('showGroupOnMain')}
    checked={!group.hidden}
    onchange={(shown) => void editor.setHidden(group.id, !shown)}
  />
</Section>
{#if master}<LockField {editor} fader={master} />{/if}
