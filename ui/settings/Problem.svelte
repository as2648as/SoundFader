<!-- 插件的排法、樣式或小工具不能用的原因 -->
<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { MODULES, Plugin } from '../state/api.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import Card from './parts/Card.svelte'

  let { panel, plugin, ability }: { panel: Panel; plugin: Plugin; ability: (typeof MODULES)[number] } = $props()

  const problem = $derived(plugin[ability]?.problem)
</script>

{#if problem}
  <Card icon="alert" title={t(`${ability}.failed`, { plugin: panel.say(plugin.name) })} note={t(`module.failed.${problem}`)} bad live="status">
    {#snippet control()}
      <button type="button" onclick={() => panel.run('plugin.restart', { id: plugin.id })}>{t('button.restart')}</button>
    {/snippet}
  </Card>
{/if}
