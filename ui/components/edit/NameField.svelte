<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fader } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import ColorInput from '../base/ColorInput.svelte'
  import TextInput from '../base/TextInput.svelte'
  import Section from './Section.svelte'

  interface Props {
    editor: Editor
    fader: Fader
    title: string
  }

  let { editor, fader, title }: Props = $props()

  /** 沒有取名時的名稱；總推桿用提示文字表示，推桿直接帶入，方便接著修改。 */
  const original = $derived(editor.host.channelName({ ...fader, name: null }))

  function rename(text: string) {
    const name = text.trim()
    void editor.updateLook(fader, { name: name === original && !editor.isSeparate(fader) ? null : name || null })
  }
</script>

<Section {title}>
  <div class="line">
    <TextInput
      label={title}
      value={fader.name ?? (fader.master ? '' : original)}
      placeholder={original}
      oninput={rename}
    />
    <ColorInput label={t('color')} value={fader.color} oninput={(color) => void editor.updateLook(fader, { color })} />
  </div>
</Section>

<style>
  .line {
    display: flex;
    gap: 6px;
  }
</style>
