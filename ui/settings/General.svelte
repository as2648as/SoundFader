<script lang="ts">
  import SelectField from '../components/base/SelectField.svelte'
  import SwitchRow from '../components/base/SwitchRow.svelte'
  import { systemLocale, t } from '../i18n/index.svelte.ts'
  import type { Settings } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'

  let { panel }: { panel: Panel } = $props()

  const settings = $derived(panel.settings)

  /** 語言名稱用各自的文字，看不懂目前的語言時也找得到。 */
  const NAMES = { 'zh-TW': '繁體中文', 'zh-CN': '简体中文', ja: '日本語', en: 'English' }
  const languages: { value: Settings['language']; label: string }[] = $derived([
    { value: 'system', label: `${t('followSystem')} (${NAMES[systemLocale(navigator.languages)]})` },
    ...(Object.keys(NAMES) as (keyof typeof NAMES)[]).map((value) => ({ value, label: NAMES[value] })),
  ])
</script>

<SelectField
  label={t('language')}
  options={languages}
  value={settings.language}
  onchange={(language) => panel.updateSettings({ language })}
/>
<SwitchRow
  label={t('startWithWindows')}
  checked={settings.startWithWindows}
  onchange={(startWithWindows) => panel.updateSettings({ startWithWindows })}
/>
<SwitchRow
  label={t('closeToTray')}
  checked={settings.closeToTray}
  onchange={(closeToTray) => panel.updateSettings({ closeToTray })}
/>
<SwitchRow
  label={t('alwaysOnTop')}
  checked={settings.alwaysOnTop}
  onchange={(alwaysOnTop) => panel.updateSettings({ alwaysOnTop })}
/>
<h3>{t('messages')}</h3>
<SelectField
  label={t('popup')}
  options={[
    { value: 'needed', label: t('popupNeeded') },
    { value: 'all', label: t('popupAll') },
    { value: 'none', label: t('popupNone') },
  ]}
  value={settings.popup}
  onchange={(popup) => panel.updateSettings({ popup })}
/>
<small class="note">{t('popupNote')}</small>
<SelectField
  label={t('aiMark')}
  options={[
    { value: 'flash', label: t('aiMarkFlash') },
    { value: 'tag', label: t('aiMarkTag') },
    { value: 'none', label: t('aiMarkNone') },
  ]}
  value={settings.aiMark}
  onchange={(aiMark) => panel.updateSettings({ aiMark })}
/>
