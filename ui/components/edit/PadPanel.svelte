<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Pad } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import Segmented from '../base/Segmented.svelte'
  import TextInput from '../base/TextInput.svelte'
  import PadActions from './PadActions.svelte'
  import PadLook from './PadLook.svelte'
  import Section from './Section.svelte'

  let { editor, pad }: { editor: Editor; pad: Pad } = $props()
</script>

<Section title={t('padText')}>
  <TextInput
    label={t('padText')}
    value={pad.text}
    placeholder={t('name.untitled')}
    oninput={(text) => void editor.updatePad(pad.id, { text })}
  />
  <div class="tabs">
    <Segmented
      stretch
      label={t('padSettings')}
      options={[
        { value: 'actions', label: t('padTabActions') },
        { value: 'look', label: t('padTabLook') },
      ]}
      value={editor.padTab}
      onchange={(tab) => (editor.padTab = tab)}
    />
  </div>
</Section>
{#if editor.padTab === 'actions'}
  <PadActions {editor} {pad} />
  <button type="button" class="remove" onclick={() => void editor.removePad(pad, pad.text.trim() || t('name.untitled'))}>
    {t('remove')}
  </button>
{:else}
  <PadLook {editor} {pad} />
{/if}

<style>
  .tabs {
    margin-top: 12px;
  }

  .remove {
    margin-top: 26px;
  }
</style>
