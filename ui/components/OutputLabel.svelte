<script lang="ts">
  import type { GroupView, OutputShape } from '../state/view.ts'
  import Icon from './base/Icon.svelte'
  import Dots from './edit/Dots.svelte'
  import Meter from './Meter.svelte'

  interface Props {
    group: GroupView
    shape: OutputShape
    showEngineInfo: boolean
    /** 名稱旁的插件名稱。 */
    note?: string
    /** 顯示可以拖曳的圓點。 */
    movable?: boolean
  }

  let { group, shape, showEngineInfo, note, movable = false }: Props = $props()

  const name = $derived(shape === 'current' ? group.name : group.shortName)
  /** 分頁和總推桿一樣依標題設定顯示；其他擺法一定有圖示與名稱。 */
  const hasIcon = $derived(shape !== 'tab' || group.titleStyle !== 'text')
  const hasName = $derived(shape !== 'tab' || group.titleStyle !== 'icon')
</script>

{#snippet icon()}
  {#if hasIcon}<span class="icon"><Icon icon={group.icon} /></span>{/if}
{/snippet}

<span class={['label', shape]}>
  {#if shape !== 'tab'}{@render icon()}{/if}
  <span class="text">
    <span class="heading">
      {#if shape === 'tab'}{@render icon()}{/if}
      {#if hasName}
        <span class="name">
          <!-- 只留圖示時名稱排成兩行，讓「OUT1.MAIN」在句點前換行 -->
          {#each shape === 'rail' ? name.split(/(?=\.)/) : [name] as part, index}{#if index > 0}<wbr />{/if}{part}{/each}
        </span>
      {/if}
      {#if note}<small class="note">{note}</small>{/if}
      {#if movable && shape === 'tab'}<span class="dots"><Dots small /></span>{/if}
    </span>
    {#if showEngineInfo && group.engineInfo}<small class="engine">{group.engineInfo}</small>{/if}
    <!-- 沒有總輸出時保留位置，各項目的名稱才會對齊 -->
    <span class="meter">
      {#if group.hasMaster}<Meter id={group.id} scale="linear" split={false} horizontal />{/if}
    </span>
  </span>
  {#if movable && (shape === 'row' || shape === 'option')}<span class="dots"><Dots small /></span>{/if}
</span>

<style>
  .dots {
    flex: none;
    opacity: 0.6;
  }

  .label {
    --icon-size: 18px;

    display: flex;
    flex: 1;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }

  .icon {
    display: grid;
    flex: none;
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  .heading {
    display: block;
  }

  .name {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    color: var(--dim);
    font-size: 11px;
  }

  .engine {
    display: block;
    line-height: 14px;
  }

  .meter {
    display: block;
    height: 4px;
    margin-top: 2px;
    border-radius: 2px;
  }

  .tab {
    --icon-size: 17px;

    .dots {
      position: absolute;
      top: 4px;
      right: 0;
    }

    .heading {
      position: relative;
      display: flex;
      align-items: center;
      justify-content: center;
      gap: 5px;
      max-width: 176px;
      min-height: 21px;
      margin-inline: auto;
      padding: 0 12px;
    }

    .name {
      min-width: 0;
    }

    .meter {
      margin-top: 3px;
    }
  }

  .rail {
    flex-direction: column;
    gap: 1px;

    .text {
      flex: none;
      width: 100%;
    }

    .name {
      display: -webkit-box;
      -webkit-box-orient: vertical;
      -webkit-line-clamp: 2;
      line-clamp: 2;
      font-size: 10px;
      line-height: 12px;
      white-space: normal;
      overflow-wrap: anywhere;
    }

    .engine {
      display: none;
    }

    .meter {
      margin-top: 3px;
    }
  }

  .option {
    .text {
      display: grid;
      grid-template-columns: minmax(0, 1fr) minmax(70px, 32%);
      align-items: center;
      gap: 12px;
    }

    .engine {
      display: none;
    }

    .meter {
      margin: 0;
    }
  }

  .current {
    gap: 10px;

    .heading {
      display: flex;
      align-items: baseline;
      gap: 8px;
    }

    .name {
      min-width: 0;
      font-weight: 600;
    }

    .note {
      flex: none;
    }

    .meter {
      margin-top: 3px;
    }
  }

  @container panel (max-width: 500px) {
    .tab .heading {
      padding: 0 10px;
    }
  }
</style>
