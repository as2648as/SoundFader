<!-- 清單與分頁的主畫面：一個輸出時用滿空間，好幾個時各自一張卡片，下面是自訂按鈕區 -->
<script lang="ts">
  import { fromAction } from 'svelte/attachments'
  import type { Direction, LayoutPlugin } from '../../../ui/layout-plugins/api.ts'
  import type { CardsPart, GroupPart, Host, ViewProps } from '../../../ui/layout-plugins/view.ts'
  import { heightOf, look, widthOf } from '../../../ui/layout-plugins/kit/options.ts'
  import { ordered } from './ordered.ts'
  import { say, TEXTS } from './texts.ts'

  interface Props {
    host: Host
    options: ViewProps['options']
    /** 要顯示的輸出，至少一個；沒有任何輸出時是空的。 */
    shown: readonly string[]
    /** 收起其中一個。 */
    onclose?: (id: string) => void
  }

  let { host, options, shown, onclose = () => {} }: Props = $props()

  /** 和「依序排列」的「自動」相同。 */
  const TOGETHER: CardsPart['layout'] = { arrange: ((input) => ordered(input, null)) satisfies LayoutPlugin['arrange'], look }

  const group = $derived(shown.length === 1 ? host.groups.find(({ id }) => id === shown[0]) : undefined)
  const direction = $derived(options.direction as Direction)
  const height = $derived(heightOf(options))
  const width = $derived(widthOf(options))
  const align = $derived(options.faderAlign as GroupPart['align'])
  const hasOptions = $derived(group !== undefined && group.badges.length + group.options.length > 0)
</script>

<!-- 換擺法時留在原處，不重新建立 -->
<div class="content" {@attach fromAction(host.parts.workspace, () => {})}>
  <main class={{ titled: hasOptions }} {@attach fromAction(host.parts.scroll, () => ({}))}>
    {#if group}
      <div class="title" {@attach fromAction(host.parts.title, () => ({ id: group.id, only: 'options' as const }))}></div>
    {/if}
    <div class={['frame', { fills: group && direction === 'vertical' }]}>
      {#if group}
        <div
          class={['view', { stretched: height === null }]}
          {@attach fromAction(host.parts.group, () => ({ id: group.id, direction, place: 'single' as const, align, faderHeight: height, faderWidth: width }))}
          {@attach fromAction(host.parts.scroll, () => ({ fade: true }))}
        ></div>
      {:else if shown.length > 0}
        <div
          class="view"
          {@attach fromAction(host.parts.cards, () => ({ groups: shown, layout: TOGETHER, options, onclose }))}
          {@attach fromAction(host.parts.scroll, () => ({ fade: true }))}
        ></div>
      {:else}
        <div class="view" {@attach fromAction(host.parts.scroll, () => ({ fade: true }))}>
          <div class="empty">
            <span>{say(TEXTS.allHidden, host.language)}</span>
            <button type="button" onclick={() => host.edit()}>{say(TEXTS.editLayout, host.language)}</button>
          </div>
        </div>
      {/if}
    </div>
    <div class="pads" {@attach fromAction(host.parts.pads, () => {})}></div>
  </main>
</div>

<style>
  .content {
    flex: 1;
    min-height: 0;
  }

  main {
    display: flex;
    flex: 1;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    padding: 10px;
    overflow: hidden auto;
  }

  .title,
  .pads {
    flex: none;
  }

  .titled .title {
    margin-bottom: 8px;
  }

  .frame {
    position: relative;
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    min-height: 218px;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--content);
    overflow: hidden;
  }

  /* 捲軸放進外框右側的內距；空間固定保留，出現與否都不會讓推桿左右跳動 */
  .view {
    display: flex;
    flex: 1 1 0;
    flex-direction: column;
    min-height: 0;
    margin-right: -8px;
    overflow: hidden auto;
    scrollbar-gutter: stable;

    > :global(*) {
      flex: none;
      width: 100%;
      margin-block: auto;
    }
  }

  /* 直向只看一個時，高度由推桿決定，再放不下才捲動整個主畫面 */
  .fills {
    min-height: min-content;

    > .view {
      flex-basis: auto;
    }

    > .stretched > :global(*) {
      height: 100%;
    }
  }

  .empty {
    display: grid;
    place-content: center;
    justify-items: center;
    gap: 12px;
    min-height: 180px;
    color: var(--dim);
  }

  @container content (max-width: 500px) {
    .frame {
      padding: 6px;
    }
  }

  /* 矮視窗：只縮小上下的間距 */
  @container panel (height < 520px) {
    main {
      padding-block: 6px;
    }

    .titled .title {
      margin-bottom: 4px;
    }

    .frame {
      padding-block: 4px;

      &:not(.fills) {
        min-height: 180px;
      }
    }
  }
</style>
