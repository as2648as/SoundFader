<script lang="ts">
  import { fromAction } from 'svelte/attachments'
  import type { Direction, Text } from '../../../ui/layout-plugins/api.ts'
  import type { GroupPart, OutputsPart, ViewProps } from '../../../ui/layout-plugins/view.ts'
  import Edge from './Edge.svelte'
  import { LIST_WIDTH, listWidth, placementFor } from './outputs.ts'
  import { TEXTS } from './texts.ts'

  let { host, options }: ViewProps = $props()

  const say = (text: Text) => text[host.language] ?? text.en

  let panelWidth = $state<number>()
  /** 正在拖曳清單的邊線。 */
  let preview = $state<number | null>(null)

  const group = $derived(host.groups.find(({ id }) => id === host.selected))
  const direction = $derived(options.direction as Direction)
  const align = $derived(options.align as GroupPart['align'])
  const position = $derived(options.outputs as Parameters<typeof placementFor>[0])
  const placement = $derived(group && panelWidth !== undefined ? placementFor(position, panelWidth) : null)
  const side = $derived(position === 'right' ? 'right' : 'left')
  const fit = (wanted: number) => listWidth(wanted, panelWidth!)
  const width = $derived(placement === 'list' ? (preview ?? fit(options.listWidth as number)) : null)
  const shape: OutputsPart['shape'] | null = $derived(placement === 'list' ? (width === LIST_WIDTH.icons ? 'icons' : 'list') : placement)
  const hasOptions = $derived(group !== undefined && group.badges.length + group.options.length > 0)
</script>

<div class={['layout', { beside: width !== null, reversed: side === 'right' }]} bind:clientWidth={panelWidth}>
  {#if shape}
    <div class="outputs" style:width={width === null ? undefined : `${width}px`} {@attach fromAction(host.parts.outputs, () => ({ shape }))}></div>
  {/if}
  {#if width !== null}
    <Edge
      label={say(TEXTS.resizeList)}
      {width}
      {side}
      {fit}
      onpreview={(to) => (preview = to)}
      onchange={(to) => host.setOption('listWidth', to)}
    />
  {/if}
  <!-- 換擺法時留在原處，不重新建立 -->
  <div class="content" {@attach fromAction(host.parts.workspace, () => {})}>
    <main class={{ titled: hasOptions }} {@attach fromAction(host.parts.scroll, () => ({}))}>
      {#if group}
        <div class="title" {@attach fromAction(host.parts.title, () => ({ id: group.id, only: 'options' as const }))}></div>
      {/if}
      <div class={['frame', { fills: direction === 'vertical' }]}>
        {#if group}
          <div
            class="view"
            data-mode="single"
            {@attach fromAction(host.parts.group, () => ({ id: group.id, direction, place: 'single' as const, align }))}
            {@attach fromAction(host.parts.scroll, () => ({ fade: true }))}
          ></div>
        {:else}
          <div class="view" {@attach fromAction(host.parts.scroll, () => ({ fade: true }))}>
            <div class="empty">
              <span>{say(TEXTS.allHidden)}</span>
              <button type="button" onclick={() => host.edit()}>{say(TEXTS.editLayout)}</button>
            </div>
          </div>
        {/if}
      </div>
      <div class="pads" {@attach fromAction(host.parts.pads, () => {})}></div>
    </main>
  </div>
</div>

<style>
  .layout {
    position: relative;
    display: flex;
    flex: 1;
    flex-direction: column;

    &.beside {
      flex-direction: row;

      &.reversed {
        flex-direction: row-reverse;
      }
    }
  }

  .outputs {
    flex: none;

    .beside > & {
      display: flex;
    }
  }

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
    background: rgb(0 0 0 / 0.18);
    overflow: hidden;

    &.fills {
      min-height: 288px;
    }
  }

  /* 標題有選項時多佔一行，推桿讓出同樣的高度，最小的視窗才不用捲動 */
  main.titled .fills {
    --fader-flex: 1 1 68px;
    --fader-min: 68px;

    min-height: 255px;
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

  .fills .view > :global(*) {
    height: 100%;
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

  /* 矮視窗：只縮小上下的間距，讓推桿與一列按鈕不用捲動。推桿最矮 56px，再放不下才捲動 */
  @container panel (height < 520px) {
    main {
      padding-block: 6px;
    }

    .titled .title {
      margin-bottom: 4px;
    }

    .frame {
      min-height: 180px;
      padding-block: 4px;
    }

    /* 高度由推桿的內容決定，標題有兩行或多一行選項時都不會重疊 */
    main .frame.fills {
      --fader-flex: 1 1 56px;
      --fader-min: 56px;

      min-height: min-content;

      .view {
        flex-basis: auto;
      }
    }
  }
</style>
