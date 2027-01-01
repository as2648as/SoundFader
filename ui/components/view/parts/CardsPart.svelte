<!-- 好幾個輸出的卡片，和只算位置的排法用同一個元件；哪些輸出、放在哪裡由插件決定 -->
<script lang="ts">
  import type { LayoutPlugin } from '../../../layout-plugins/api.ts'
  import type { CardsPart } from '../../../layout-plugins/view.ts'
  import Overview from '../../Overview.svelte'
  import { menuFromEvent } from '../events.svelte.ts'
  import type { PartProps } from '../parts.svelte.ts'

  let { ui, element, part }: PartProps<CardsPart> = $props()

  const { panel, popups } = $derived(ui)
  /** 顯示哪些由插件決定，所以一律是展開的；只有總輸出的維持原樣。 */
  const groups = $derived(
    panel.groups.filter(({ id }) => part.groups.includes(id)).map((group) => (group.foldable ? { ...group, folded: false } : group)),
  )
  const given = $derived(part.layout)
  const layout: LayoutPlugin = $derived({
    api: 1,
    id: panel.look.layout.id,
    name: { en: '' },
    icon: '',
    arrange: (input) => given.arrange(input),
    ...(given.look && { look: (options) => given.look!(options) }),
  })

  $effect(() => {
    const onmenu = menuFromEvent(popups.openChannelMenu)
    element.addEventListener('contextmenu', onmenu)
    return () => element.removeEventListener('contextmenu', onmenu)
  })
</script>

{#if !panel.look.stylePending}
  <Overview
    {panel}
    {layout}
    options={part.options}
    {groups}
    events={ui.channels}
    onmenu={popups.openChannelMenu}
    onproblem={() => ui.onerror(new Error('cards 的 layout 沒有算出正確的結果'))}
    onclose={(id) => part.onclose(id)}
  />
{/if}
