<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fader } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import Section from './Section.svelte'

  let { editor, fader }: { editor: Editor; fader: Fader } = $props()

  const locked = $derived(fader.slot !== null)
</script>

<Section title={t('position')}>
  <button
    type="button"
    aria-pressed={locked}
    onclick={() => void editor.updateFader(fader.id, { locked: !locked })}
  >
    <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true">
      <path
        d="M3 5V3.6a3 3 0 0 1 6 0V5h.5c.3 0 .5.2.5.5v5c0 .3-.2.5-.5.5h-7a.5.5 0 0 1-.5-.5v-5c0-.3.2-.5.5-.5H3Zm1.3 0h3.4V3.6a1.7 1.7 0 0 0-3.4 0V5Z"
      />
    </svg>
    {t('lockPosition')}
  </button>
  {#if fader.slot !== null}<small>{t('lockedAt', { slot: fader.slot + 1 })}</small>{/if}
</Section>

<style>
  button {
    display: inline-flex;
    align-items: center;
    gap: 6px;

    &[aria-pressed='true'] {
      border-color: var(--live);
    }
  }
</style>
