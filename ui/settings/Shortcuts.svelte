<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import { t } from '../i18n/index.svelte.ts'
  import { featureItems, padItems } from '../shortcuts/items.ts'
  import ShortcutField from '../shortcuts/ShortcutField.svelte'
  import type { Panel } from '../state/panel.svelte.ts'

  let { panel }: { panel: Panel } = $props()

  const { host } = $derived(panel.editor)

  /** 在這一頁清除後仍然列出，焦點不會消失，也能馬上重新指定。 */
  const listed = new SvelteSet<string>()
  $effect.pre(() => {
    for (const { id, keys } of padItems(host)) if (keys !== null) listed.add(id)
  })
  const pads = $derived(padItems(host).filter(({ id, keys }) => keys !== null || listed.has(id)))
</script>

<p class="note">{t('shortcutsNote')}</p>
{#each featureItems(host) as item (item.id)}<ShortcutField {host} {item} />{/each}
<h3>{t('shortcutPads')}</h3>
{#each pads as item (item.id)}<ShortcutField {host} {item} />{/each}
<p class="note">{t('shortcutPadsNote')}</p>

<style>
  p {
    margin: 8px 0;
  }
</style>
