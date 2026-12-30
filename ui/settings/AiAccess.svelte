<script lang="ts">
  import { onDestroy } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import Card from './parts/Card.svelte'
  import Pick from './parts/Pick.svelte'
  import Section from './parts/Section.svelte'

  let { panel }: { panel: Panel } = $props()

  const LEVELS = ['off', 'view', 'control', 'ask'] as const
  const SHOWN_MS = 1600

  const level = $derived(panel.aiAccess)

  let result = $state<'copied' | 'copyFailed' | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined
  onDestroy(() => clearTimeout(timer))

  async function copy() {
    try {
      await navigator.clipboard.writeText(await panel.aiSetup())
      result = 'copied'
    } catch (error) {
      console.warn('無法複製連線設定', error)
      result = 'copyFailed'
    }
    clearTimeout(timer)
    timer = setTimeout(() => (result = null), SHOWN_MS)
  }
</script>

<Section>
  <Card icon="creation" title={t('aiTools')} note={t(`accessNote.${level}`)}>
    {#snippet control()}
      <Pick
        label={t('aiTools')}
        options={LEVELS.map((value) => ({ value, label: t(`access.${value}`) }))}
        value={level}
        onchange={(to) => panel.setAiAccess(to)}
      />
    {/snippet}
  </Card>
  <Card icon="content-copy" title={t('copySetup')} disabled={level === 'off'}>
    {#snippet control()}
      <button type="button" aria-label={result ? undefined : t('copySetup')} onclick={copy}>{t(result ?? 'copy')}</button>
    {/snippet}
  </Card>
</Section>
