<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Pad } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import Segmented from '../base/Segmented.svelte'
  import TextInput from '../base/TextInput.svelte'
  import PadFunction from './PadFunction.svelte'
  import PadLook from './PadLook.svelte'
  import Section from './Section.svelte'

  let { editor, pad }: { editor: Editor; pad: Pad } = $props()
</script>

<Segmented
  stretch
  label={t('padSettings')}
  options={[
    { value: 'function', label: t('padTabFunction') },
    { value: 'look', label: t('padTabLook') },
  ]}
  value={editor.padTab}
  onchange={(tab) => (editor.padTab = tab)}
/>
{#if editor.padTab === 'function'}
  <PadFunction {editor} {pad} />
{:else}
  <Section title={t('padText')}>
    <TextInput
      label={t('padText')}
      value={pad.text}
      placeholder={t('name.untitled')}
      oninput={(text) => void editor.updatePad(pad.id, { text })}
    />
  </Section>
  <PadLook {editor} {pad} />
{/if}
