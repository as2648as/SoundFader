<!-- 這支推桿從 SoundFader 最高能調到多少 -->
<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import { DEFAULT_MAX_DB, formatDb, HIGHEST_MAX_DB, MIN_DB } from '../../layout/fader.ts'
  import type { Fader } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import NumberInput from '../base/NumberInput.svelte'
  import Section from './Section.svelte'

  let { editor, fader }: { editor: Editor; fader: Fader } = $props()

  const wanted = $derived(fader.maxDb ?? DEFAULT_MAX_DB)
  const software = $derived(fader.range?.software ?? null)
  const note = $derived(
    software !== null && wanted > software
      ? t('maxVolumeSoftware', { max: formatDb(software) })
      : t(wanted > DEFAULT_MAX_DB ? 'maxVolumeLoud' : 'maxVolumeHint'),
  )
  const set = (maxDb: number | null) => void editor.updateFader(fader.id, { maxDb })
</script>

<Section title={t('maxVolume')}>
  <div>
    <NumberInput label={t('maxVolume')} value={wanted} min={MIN_DB} max={HIGHEST_MAX_DB} step={0.1} onchange={set} /> dB
  </div>
  <small>{note}</small>
  {#if fader.maxDb !== null}<button type="button" onclick={() => set(null)}>{t('maxVolumeReset')}</button>{/if}
</Section>

<style>
  div {
    color: var(--dim);
  }

  button {
    margin-top: 8px;
  }
</style>
