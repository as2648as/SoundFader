<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fader } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import IconPicker from '../base/IconPicker.svelte'
  import { DEFAULT_ICON } from '../base/icons.ts'
  import Segmented from '../base/Segmented.svelte'
  import Section from './Section.svelte'

  let { editor, fader }: { editor: Editor; fader: Fader } = $props()

  const DEFAULT = 'default'

  const fromPlugin = $derived(fader.icon !== null && 'plugin' in fader.icon)
  const builtin = $derived(fader.icon === null ? DEFAULT_ICON : 'builtin' in fader.icon ? fader.icon.builtin : null)
  const shown = $derived(fader.title ?? editor.host.data().settings.title ?? (fromPlugin ? 'both' : 'text'))

  const original = $derived(
    // 使用者能接的來源是裝置，沒有自己的圖示
    fader.master || editor.host.data().groups[fader.group].routable
      ? undefined
      : {
          label: t('originalIcon'),
          icon: fromPlugin ? editor.host.icons.view(fader.icon) : null,
          onselect: () => void editor.updateFader(fader.id, { icon: null }),
        },
  )
</script>

<Section title={t('titleStyle')}>
  <Segmented
    label={t('titleStyle')}
    options={[
      { value: DEFAULT, label: t('titleDefault') },
      { value: 'text', label: t('titleText') },
      { value: 'icon', label: t('titleIcon') },
      { value: 'both', label: t('titleBoth') },
    ]}
    value={fader.title ?? DEFAULT}
    onchange={(title) => void editor.updateFader(fader.id, { title: title === DEFAULT ? null : title })}
  />
  <div class="icons">
    <IconPicker
      label={t('icon')}
      value={builtin}
      {original}
      onchange={(icon) => void editor.updateFader(fader.id, { icon })}
    />
  </div>
  {#if shown === 'text'}<small>{t('iconHint')}</small>{/if}
</Section>

<style>
  .icons {
    margin-top: 8px;
  }
</style>
