<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fader } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import Segmented from '../base/Segmented.svelte'
  import SwitchRow from '../base/SwitchRow.svelte'
  import LockField from './LockField.svelte'
  import MaxVolumeField from './MaxVolumeField.svelte'
  import NameField from './NameField.svelte'
  import RouteFields from './RouteFields.svelte'
  import Section from './Section.svelte'
  import StyleField from './StyleField.svelte'
  import TitleFields from './TitleFields.svelte'

  let { editor, fader }: { editor: Editor; fader: Fader } = $props()
</script>

{#if !fader.master && editor.canSeparate(fader)}
  <div class="scope">
    <SwitchRow
      label={t('onlyThisFader')}
      note={t('onlyThisFaderHint', { source: editor.host.channelName({ ...fader, name: null }) })}
      checked={editor.isSeparate(fader)}
      onchange={(separate) => editor.setSeparate(fader, separate)}
    />
  </div>
{/if}
<NameField {editor} {fader} title={t('nameAndColor')} />
<TitleFields {editor} {fader} />
<StyleField {editor} {fader} />
{#if fader.range}<MaxVolumeField {editor} {fader} />{/if}
{#if !fader.master && editor.host.data().groups[fader.group].routable}<RouteFields {editor} {fader} />{/if}
<Section title={t('signalPath')}>
  <Segmented
    label={t('signalPath')}
    options={[
      { value: 'direct', label: t('direct') },
      { value: 'vst', label: 'VST', disabled: true, note: t('vstLater') },
    ]}
    value={fader.path as 'direct' | 'vst'}
    onchange={() => {}}
  />
  <small>{t('directHint')} {t('vstLater')}</small>
</Section>
<Section title={t('visibility')}>
  <SwitchRow
    label={t('showOnMain')}
    checked={!fader.hidden}
    onchange={(shown) => void editor.setHidden(fader.id, !shown)}
  />
</Section>
{#if !fader.hidden}<LockField {editor} {fader} />{/if}
{#if fader.removable}
  <button type="button" class="remove" onclick={() => void editor.removeFader(fader.id)}>{t('remove')}</button>
{/if}

<style>
  /* 後面接的是有標題的段落，不需要分隔線 */
  .scope > :global(.field) {
    border-bottom: 0;
  }

  .remove {
    margin-top: 12px;
  }
</style>
