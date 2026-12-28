<script lang="ts">
  import Notice from '../components/Notice.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'

  let { panel }: { panel: Panel } = $props()

  const scenes = $derived(panel.snapshot.scenes)
  /** 沒有任何軟體連線時，套用不會有作用。 */
  const canApply = $derived(Object.values(panel.snapshot.plugins).some((plugin) => plugin.state === 'connected'))
  let removed = $state.raw<{ name: string; undo: string } | null>(null)

  function rename(id: string, name: string, input: HTMLInputElement) {
    const next = input.value.trim()
    // 沒有名稱就無法在按鈕的清單裡辨認
    input.value = next || name
    if (next && next !== name) panel.run('scene.update', { id, name: next })
  }

  async function remove(id: string, name: string) {
    const { undo } = await panel.request('scene.remove', { id })
    removed = { name, undo }
  }
</script>

<small class="note">{t('scenesNote')}</small>
{#each scenes as { id, name } (id)}
  <div class="scene">
    <input
      type="text"
      maxlength="40"
      value={name}
      aria-label={t('sceneNameLabel')}
      onchange={(event) => rename(id, name, event.currentTarget)}
    />
    <button type="button" disabled={!canApply} onclick={() => panel.run('scene.apply', { id })}>{t('apply')}</button>
    <button type="button" aria-label="{t('remove')} {name}" onclick={() => remove(id, name)}>✕</button>
  </div>
{:else}
  <p>{t('noScenes')}</p>
{/each}
{#if removed}
  {#key removed}
    <Notice
      text={t('sceneRemoved', { name: removed.name })}
      action={{ label: t('undoDelete'), run: () => removed && panel.run('changes.undo', { undo: removed.undo }) }}
      onclose={() => (removed = null)}
    />
  {/key}
{/if}

<style>
  .scene {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    padding: 10px 0;
    border-bottom: 1px solid var(--line);
  }

  input {
    flex: 1 1 150px;
    min-width: 0;
  }

  p {
    color: var(--dim);
  }
</style>
