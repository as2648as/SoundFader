<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { HiddenItem } from '../state/hidden.ts'
  import Card from './parts/Card.svelte'
  import Row from './parts/Row.svelte'

  let { items }: { items: HiddenItem[] } = $props()
</script>

{#if items.length > 0}
  <Card icon="eye-off-outline" title={t('hiddenItems')} summary={t('count', { count: items.length })}>
    {#each items as { key, name, note, show } (key)}
      <Row title={name} {note}>
        <button type="button" aria-label="{t('showAgain')} {name}" onclick={show}>{t('showAgain')}</button>
      </Row>
    {/each}
  </Card>
{/if}
