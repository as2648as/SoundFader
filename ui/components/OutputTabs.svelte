<script lang="ts">
  import { tick } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import type { GroupView, OutputEvents } from '../state/view.ts'
  import OutputItem from './OutputItem.svelte'
  import { fadeSides, keepSelectedVisible } from './panel-layout.ts'
  import { onWheel } from './wheel.ts'

  interface Props {
    groups: GroupView[]
    selected: string
    showEngineInfo: boolean
    events: OutputEvents
  }

  let { groups, selected, showEngineInfo, events }: Props = $props()

  /** 會影響分頁寬度的內容；音量改變時不需要重新量測。 */
  const widths = $derived(JSON.stringify(groups.map(({ name, titleStyle }) => [name, titleStyle])))

  function fade(tabs: HTMLElement) {
    void widths
    const update = () => fadeSides(tabs)
    const observer = new ResizeObserver(update)
    observer.observe(tabs)
    tick().then(update)
    return () => observer.disconnect()
  }

  const scroll = onWheel((delta, event) => {
    ;(event.currentTarget as HTMLElement).scrollLeft += delta
  })
</script>

<div
  class="tabs"
  role="tablist"
  aria-label={t('chooseOutput')}
  onscroll={(event) => fadeSides(event.currentTarget)}
  {@attach scroll}
  {@attach fade}
  {@attach (tabs) => keepSelectedVisible(tabs, selected)}
>
  {#each groups as group (group.id)}
    <OutputItem {group} shape="tab" selected={group.id === selected} {showEngineInfo} {events} />
  {/each}
</div>

<style>
  .tabs {
    --fade-left: 0px;
    --fade-right: 0px;

    display: flex;
    flex: none;
    border-bottom: 1px solid var(--line);
    overflow-x: auto;
    scrollbar-width: none;
    mask-image: linear-gradient(
      90deg,
      transparent,
      #000 var(--fade-left),
      #000 calc(100% - var(--fade-right)),
      transparent
    );

    &:global([data-more-left]) {
      --fade-left: 28px;
    }

    &:global([data-more-right]) {
      --fade-right: 28px;
    }
  }
</style>
