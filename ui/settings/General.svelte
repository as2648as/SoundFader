<script lang="ts">
  import { systemLocale, t } from '../i18n/index.svelte.ts'
  import type { Settings } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import FaderPreview from './FaderPreview.svelte'
  import Card from './parts/Card.svelte'
  import NumberBox from './parts/NumberBox.svelte'
  import Pick from './parts/Pick.svelte'
  import Row from './parts/Row.svelte'
  import Section from './parts/Section.svelte'
  import Toggle from './parts/Toggle.svelte'

  let { panel }: { panel: Panel } = $props()

  const settings = $derived(panel.settings)

  /** 語言名稱用各自的文字，看不懂目前的語言時也找得到。 */
  const NAMES = { 'zh-TW': '繁體中文', 'zh-CN': '简体中文', ja: '日本語', en: 'English' }
  const languages: { value: Settings['language']; label: string }[] = $derived([
    { value: 'system', label: `${t('followSystem')} (${NAMES[systemLocale(navigator.languages)]})` },
    ...(Object.keys(NAMES) as (keyof typeof NAMES)[]).map((value) => ({ value, label: NAMES[value] })),
  ])
  const popups: { value: Settings['popup']; label: string }[] = $derived([
    { value: 'needed', label: t('popupNeeded') },
    { value: 'all', label: t('popupAll') },
    { value: 'none', label: t('popupNone') },
  ])
  const marks: { value: Settings['aiMark']; label: string }[] = $derived([
    { value: 'flash', label: t('aiMarkFlash') },
    { value: 'tag', label: t('aiMarkTag') },
    { value: 'none', label: t('aiMarkNone') },
  ])

  /** 預覽的標示從這時開始閃。 */
  let since = $state(0)
  const replay = () => (since = Date.now())
</script>

<Section>
  <Card icon="translate" title={t('language')}>
    {#snippet control()}
      <Pick label={t('language')} options={languages} value={settings.language} onchange={(language) => panel.updateSettings({ language })} />
    {/snippet}
  </Card>
  <Card icon="power" title={t('startWithWindows')}>
    {#snippet control()}
      <Toggle
        label={t('startWithWindows')}
        checked={settings.startWithWindows}
        onchange={(startWithWindows) => panel.updateSettings({ startWithWindows })}
      />
    {/snippet}
  </Card>
  <Card icon="eye-off-outline" title={t('startHidden')} note={t('startHiddenNote')}>
    {#snippet control()}
      <Toggle label={t('startHidden')} checked={settings.startHidden} onchange={(startHidden) => panel.updateSettings({ startHidden })} />
    {/snippet}
  </Card>
  <Card icon="tray-arrow-down" title={t('closeToTray')}>
    {#snippet control()}
      <Toggle label={t('closeToTray')} checked={settings.closeToTray} onchange={(closeToTray) => panel.updateSettings({ closeToTray })} />
    {/snippet}
  </Card>
</Section>
<Section title={t('faders')}>
  <Card icon="mouse" title={t('step')}>
    {#snippet control()}
      <NumberBox label={t('step')} min={0.1} max={6} step={0.1} unit="dB" value={settings.step} onchange={(step) => panel.updateSettings({ step })} />
    {/snippet}
  </Card>
  <Card icon="arrow-up-bold-outline" title={t('fineStep')}>
    {#snippet control()}
      <NumberBox
        label={t('fineStep')}
        min={0.1}
        max={6}
        step={0.1}
        unit="dB"
        value={settings.fineStep}
        onchange={(fineStep) => panel.updateSettings({ fineStep })}
      />
    {/snippet}
  </Card>
</Section>
<Section title={t('messages')}>
  <Card icon="bell-outline" title={t('popup')} note={t('popupNote')}>
    {#snippet control()}
      <Pick label={t('popup')} options={popups} value={settings.popup} onchange={(popup) => panel.updateSettings({ popup })} />
    {/snippet}
  </Card>
  <Card icon="creation" title={t('aiMark')} summary={marks.find(({ value }) => value === settings.aiMark)?.label} onopen={replay}>
    <Row title={t('aiMarkHow')}>
      <Pick
        label={t('aiMark')}
        options={marks}
        value={settings.aiMark}
        onchange={(aiMark) => {
          replay()
          panel.updateSettings({ aiMark })
        }}
      />
    </Row>
    <FaderPreview {panel} aiMark={settings.aiMark === 'none' ? null : { since, flash: settings.aiMark === 'flash' }} />
    <Row title={t('replayTitle')} disabled={settings.aiMark !== 'flash'}>
      <button type="button" onclick={replay}>{t('replay')}</button>
    </Row>
  </Card>
</Section>
