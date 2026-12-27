<script lang="ts">
  import { shortName } from '../layout/names.ts'
  import type { GroupView } from '../state/view.ts'
  import GroupOptions from './GroupOptions.svelte'

  interface Props {
    group: GroupView
    showEngineInfo: boolean
    onmenu: (x: number, y: number) => void
  }

  let { group, showEngineInfo, onmenu }: Props = $props()
</script>

<div class="group-title">
  <h3>
    <span title={group.name}>{shortName(group.name)}</span>
    {#if showEngineInfo && group.engineInfo}<small>{group.engineInfo}</small>{/if}
  </h3>
  <GroupOptions {group} {onmenu} />
</div>

<style>
  /* 有沒有標籤都一樣高，並排的卡片才會對齊 */
  .group-title {
    --options-margin: 0;

    display: flex;
    flex: none;
    align-items: center;
    justify-content: var(--align, center);
    gap: 8px;
    min-width: 0;
    height: 24px;
    margin-bottom: 6px;
  }

  h3 {
    display: flex;
    flex: 0 1 auto;
    align-items: baseline;
    gap: 6px;
    min-width: 0;
    margin: 0;
    font-size: 14px;
  }

  span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    color: var(--dim);
    font-size: 11px;
    font-weight: 400;
    line-height: 14px;
  }

  @container card (max-width: 290px) {
    .group-title {
      gap: 5px;
    }
  }
</style>
