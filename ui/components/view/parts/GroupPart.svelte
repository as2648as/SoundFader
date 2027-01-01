<!-- 一個輸出的推桿：量出實際大小後決定名稱欄，並讓橫向的每一列分到剩下的空間 -->
<script lang="ts">
  import { tick } from 'svelte'
  import { locale } from '../../../i18n/index.svelte.ts'
  import { splitFaders } from '../../../layout/group-faders.ts'
  import type { GroupPart } from '../../../layout-plugins/view.ts'
  import GroupTitle from '../../GroupTitle.svelte'
  import OutputGroup from '../../OutputGroup.svelte'
  import { alignVariables, layOutGroup } from '../../panel-layout.ts'
  import { menuFromEvent } from '../events.svelte.ts'
  import type { PartProps } from '../parts.svelte.ts'

  let { ui, element, part }: PartProps<GroupPart> = $props()

  const { panel, popups } = $derived(ui)
  const settings = $derived(panel.settings)
  const group = $derived(panel.groups.find(({ id }) => id === part.id))
  const groupId = $derived(group?.id)
  const direction = $derived(part.direction ?? 'vertical')
  const place = $derived(part.place ?? 'group')
  const height = $derived(part.faderHeight ?? null)
  const width = $derived(part.faderWidth ?? null)
  /** 沒有標題就不能展開，所以只有加上外框時才依折疊的狀態顯示。 */
  const content = $derived(
    group && splitFaders({ folded: part.framed === true && group.folded, channels: group.channels }, part.faders),
  )

  /** 會影響版面的內容，轉成文字比較；音量改變時不需要重新量測。 */
  const shape = $derived(
    JSON.stringify([
      direction,
      place,
      part.framed,
      part.align,
      height,
      width,
      settings.soloButton,
      panel.editor.active,
      group && [group.id, group.name, group.hidden, group.folded, group.foldable, group.titleOptions],
      content?.shown.map((c) => [c.title, c.titleStyle, c.missing, c.style.id, c.styleOptions]),
    ]),
  )

  /** 內容或大小改變時重新量測；Svelte 更新完畫面後才量得到新的大小。 */
  $effect(() => {
    void [shape, locale.current]
    if (!group || panel.look.stylePending) return
    const update = () => element.firstElementChild && layOutGroup(element, place === 'single', height === null)
    const observer = new ResizeObserver(update)
    observer.observe(element)
    void tick().then(update)
    return () => observer.disconnect()
  })

  // 有外框時標在外框上
  $effect(() => {
    if (part.framed || !groupId) return
    element.dataset.group = groupId
    return () => delete element.dataset.group
  })

  $effect(() => {
    const onmenu = menuFromEvent(popups.openChannelMenu)
    element.addEventListener('contextmenu', onmenu)
    return () => element.removeEventListener('contextmenu', onmenu)
  })

  /** 直向的高度由主程式決定，見 docs/style-plugins.md 的「放在哪裡」。 */
  const fixedVariables = $derived<Record<string, string>>(
    height === null ? {} : { '--fader-flex': 'none', '--fader-min': '0', '--fader-height': `${height}px` },
  )
  $effect(() => {
    // 對齊只用在直向的推桿，橫向的標題固定置中
    const align = (direction === 'vertical' && part.align) || 'center'
    const variables = Object.entries({ ...alignVariables(align), ...fixedVariables })
    for (const [name, value] of variables) element.style.setProperty(name, value)
    return () => {
      for (const [name] of variables) element.style.removeProperty(name)
    }
  })
</script>

{#if group && content && !panel.look.stylePending}
  {#snippet faders()}
    <OutputGroup
      {group}
      channels={content.shown}
      {direction}
      look={settings}
      events={ui.channels}
      place={content.masterOnly ? 'folded' : place}
      fixed={height}
      {width}
    />
  {/snippet}
  {#if part.framed}
    <section
      class="framed"
      data-group={group.id}
      data-folded={group.folded ? '' : undefined}
      aria-label={group.name}
      {@attach (card) => ui.channels.move!.target(card, () => part.id)}
    >
      <GroupTitle
        {group}
        concealed={content.concealed}
        soloButton={settings.soloButton}
        onmenu={(...at) => popups.openChannelMenu(group.id, ...at)}
        ontoggle={() => panel.toggleFolded(group.id)}
      />
      {@render faders()}
    </section>
  {:else}
    {@render faders()}
  {/if}
{/if}

<style>
  /* 和總覽的群組相同的外觀 */
  .framed {
    container: card / inline-size;
    display: flex;
    flex-direction: column;
    height: 100%;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--panel);

    > :global(.group) {
      flex: 1 1 auto;
      min-height: 0;
    }
  }
</style>
