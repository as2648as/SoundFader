<script lang="ts">
  import { onDestroy } from 'svelte'
  import SelectField from '../components/base/SelectField.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'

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

<h3>{t('aiConnections')}</h3>
<SelectField
  label={t('aiTools')}
  options={LEVELS.map((value) => ({ value, label: t(`access.${value}`) }))}
  value={level}
  onchange={(to) => panel.setAiAccess(to)}
/>
<small class="note">{t(`accessNote.${level}`)}</small>
{#if level !== 'off'}
  <button type="button" onclick={copy}>{t(result ?? 'copySetup')}</button>
{/if}

<style>
  button {
    margin-top: 10px;
  }
</style>
