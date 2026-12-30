<!-- 選全部推桿的樣式、改它的選項並預覽 -->
<script lang="ts">
  import { styleWith } from '../components/fader/fallback.ts'
  import { locale, t } from '../i18n/index.svelte.ts'
  import type { OptionValue } from '../layout-plugins/api.ts'
  import { textOf } from '../layout/arranging.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import FaderPreview from './FaderPreview.svelte'
  import ModulePage from './ModulePage.svelte'
  import Card from './parts/Card.svelte'
  import Pick from './parts/Pick.svelte'
  import Row from './parts/Row.svelte'

  let { panel }: { panel: Panel } = $props()

  const { style } = $derived(panel)
  const previews = $derived(style.previews ?? [])
  /** 預覽的狀態，是樣式的 `previews` 的 `key`；不在裡面時是「正常」。 */
  let preview = $state('')
  const shown = $derived(previews.find(({ key }) => key === preview))

  const note = $derived.by(() => {
    if (panel.styles.length === 0) return t('noStyles')
    if (style.full) return undefined
    return t('compactNote', { name: textOf(styleWith(style, 'full').name, locale.current) })
  })

  function setOption(id: string, value: OptionValue) {
    preview = style.options?.find((option) => option.id === id)?.preview ?? preview
    panel.setStyleOption(id, value)
  }
</script>

<ModulePage
  {panel}
  ability="styles"
  title={t('stylesPage')}
  icon="tune-vertical"
  modules={panel.styles}
  current={style}
  {note}
  fields={style.options ?? []}
  values={panel.styleOptionsOf(style)}
  tagOf={({ id }) => (panel.styles.find((one) => one.id === id)?.full ? undefined : t('compactOnly'))}
  onchoose={(id) => {
    preview = ''
    panel.chooseStyle(id)
  }}
  onoption={setOption}
  onreset={panel.resetStyle}
>
  <Card icon="eye-outline" title={t('preview')} summary="" open={!panel.isFolded('preview')} onopen={(open) => panel.fold('preview', !open)}>
    <FaderPreview {panel} {style} {shown} />
    {#if previews.length > 0}
      <Row title={t('previewState')}>
        <Pick
          label={t('previewState')}
          options={[
            { value: '', label: t('previewNormal') },
            ...previews.map(({ key, name }) => ({ value: key, label: textOf(name, locale.current) })),
          ]}
          value={shown?.key ?? ''}
          onchange={(key) => (preview = key)}
        />
      </Row>
    {/if}
  </Card>
</ModulePage>
