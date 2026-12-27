<script lang="ts">
  import { onDestroy } from 'svelte'
  import Field from '../components/base/Field.svelte'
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
<Field label={t('aiTools')}>
  <select
    value={level}
    onchange={(event) => panel.setAiAccess(event.currentTarget.value as (typeof LEVELS)[number])}
  >
    {#each LEVELS as value (value)}<option {value}>{t(`access.${value}`)}</option>{/each}
  </select>
</Field>
<small class="note">{t(`accessNote.${level}`)}</small>
{#if level !== 'off'}
  <button type="button" onclick={copy}>{t(result ?? 'copySetup')}</button>
{/if}

<style>
  h3 {
    margin: 24px 0 8px;
    color: var(--dim);
    font-size: 13px;
    font-weight: 600;
  }

  select {
    width: 180px;
    color: var(--text);
  }

  .note {
    display: block;
    margin-top: 8px;
    color: var(--dim);
    font-size: 12px;
  }

  button {
    margin-top: 10px;
  }
</style>
