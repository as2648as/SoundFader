<!-- 選全部推桿的樣式、改它的選項並預覽；主畫面與系統匣小面板共用這一頁的內容 -->
<script lang="ts">
  import { styleWith } from '../components/fader/fallback.ts'
  import { locale, t } from '../i18n/index.svelte.ts'
  import { textOf } from '../layout/arranging.ts'
  import type { Look } from '../state/look.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import FaderPreview from './FaderPreview.svelte'
  import ModulePage from './ModulePage.svelte'
  import Card from './parts/Card.svelte'
  import Pick from './parts/Pick.svelte'
  import Row from './parts/Row.svelte'

  /** `look` 是改哪一個畫面的；沒寫時是主畫面。 */
  let { panel, look = panel.look }: { panel: Panel; look?: Look } = $props()

  const { style } = $derived(look)
  const previews = $derived(style.previews ?? [])
  /** 預覽的狀態，是樣式的 `previews` 的 `key`；不在裡面時是「正常」。 */
  let preview = $state('')
  const shown = $derived(previews.find(({ key }) => key === preview))

  const note = $derived.by(() => {
    if (panel.styles.length === 0) return t('noStyles')
    if (style.full) return undefined
    return t('compactNote', { name: textOf(styleWith(style, 'full').name, locale.current) })
  })

  /** 換成看得出這個選項的預覽。 */
  const show = (id: string) => (preview = style.options?.find((option) => option.id === id)?.preview ?? preview)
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
  values={look.styleOptionsOf(style)}
  tagOf={({ id }) => (panel.styles.find((one) => one.id === id)?.full ? undefined : t('compactOnly'))}
  onchoose={(id) => {
    preview = ''
    look.chooseStyle(id)
  }}
  onpreview={(id, value) => {
    show(id)
    look.previewStyleOption(id, value)
  }}
  onoption={(id, value) => {
    show(id)
    look.setStyleOption(id, value)
  }}
  onreset={look.resetStyle}
>
  <Card icon="eye-outline" title={t('preview')} summary="" open={!panel.isFolded('preview')} onopen={(open) => panel.fold('preview', !open)}>
    <FaderPreview {panel} {look} {style} {shown} />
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
