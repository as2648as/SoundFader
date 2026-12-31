<script lang="ts">
  import { SvelteSet } from 'svelte/reactivity'
  import { locale, t } from '../i18n/index.svelte.ts'
  import { textOf } from '../layout/arranging.ts'
  import { FEATURES, layoutAt } from '../shortcuts/features.ts'
  import { featureItems, padItems } from '../shortcuts/items.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import Card from './parts/Card.svelte'
  import Section from './parts/Section.svelte'
  import ShortcutCard from './ShortcutCard.svelte'

  let { panel }: { panel: Panel } = $props()

  const { host } = $derived(panel.editor)

  /** 目前沒有那麼多排法時，只列出已經指定的。 */
  const features = $derived(
    featureItems(host).filter(({ id, keys }) => keys !== null || FEATURES[id]?.section !== 'layoutsPage' || layoutAt(panel, id)),
  )
  const sections = $derived(
    [undefined, 'faders', 'layoutsPage'].map((title) => ({
      title: title as 'faders' | 'layoutsPage' | undefined,
      items: features.filter(({ id }) => FEATURES[id]?.section === title),
    })),
  )
  const nameOf = (id: string) => {
    const layout = layoutAt(panel, id)
    return layout && textOf(layout.name, locale.current)
  }

  /** 在這一頁清除後仍然列出，焦點不會消失，也能馬上重新指定。 */
  const listed = new SvelteSet<string>()
  $effect.pre(() => {
    for (const { id, keys } of padItems(host)) if (keys !== null) listed.add(id)
  })
  const pads = $derived(padItems(host).filter(({ id, keys }) => keys !== null || listed.has(id)))
</script>

<p>{t('shortcutsNote')}</p>
{#each sections as { title, items } (title)}
  <Section title={title && t(title)}>
    {#each items as item (item.id)}<ShortcutCard {host} {item} icon={FEATURES[item.id]?.icon} note={nameOf(item.id)} />{/each}
  </Section>
{/each}
<Section title={t('shortcutPads')}>
  {#each pads as item (item.id)}<ShortcutCard {host} {item} icon="dock-bottom" />{/each}
  <Card icon="information-outline" title={t('shortcutPadsHow')} note={t('shortcutPadsNote')} />
</Section>

<style>
  p {
    margin: 0 0 16px;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }
</style>
