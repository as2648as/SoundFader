<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import { sectionsOf } from '../layout/outputs.ts'
  import type { GroupView, OutputEvents } from '../state/view.ts'
  import OutputItem from './OutputItem.svelte'
  import { keepSelectedVisible } from './panel-layout.ts'

  interface Props {
    groups: GroupView[]
    selected: string
    /** `row` 有圖示與名稱，`rail` 只留圖示加小字，`option` 是選擇列展開的清單。 */
    shape: 'row' | 'rail' | 'option'
    /** 展開的清單由選擇列決定寬度。 */
    width?: number
    showEngineInfo: boolean
    events: OutputEvents
  }

  let { groups, selected, shape, width, showEngineInfo, events }: Props = $props()

  const sections = $derived(sectionsOf(groups))
</script>

<div
  class={['list scroll', shape]}
  role="tablist"
  aria-orientation="vertical"
  aria-label={t('chooseOutput')}
  style:width={width === undefined ? undefined : `${width}px`}
  {@attach (list) => keepSelectedVisible(list, selected)}
>
  {#each sections as section (section.id)}
    {#if sections.length > 1}<div class="heading">{section.name}</div>{/if}
    <div class="section">
      {#each section.outputs as group (group.id)}
        <OutputItem {group} {shape} selected={group.id === selected} {showEngineInfo} {events} />
      {/each}
    </div>
  {/each}
</div>

<style>
  .list {
    flex: none;
    padding: 8px 6px;
    overflow: hidden auto;
  }

  .heading {
    padding: 8px 8px 4px;
    color: var(--dim);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.02em;

    &:first-child {
      padding-top: 2px;
    }
  }

  .section {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 2px;
  }

  .rail {
    scrollbar-width: none;

    .heading {
      padding-inline: 0;
      font-size: 10px;
      text-align: center;
    }
  }

  /* 展開的清單由外框捲動 */
  .option {
    padding: 0;
    overflow: visible;
  }
</style>
