<!-- 狀態列的小工具；放不下的收進「⋯」，收起來的照樣執行，打開清單時只是換位置顯示 -->
<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import { useFaderMove } from './context.ts'
  import FloatingPanel from './FloatingPanel.svelte'
  import { ViewEvents, type Popups } from './view/events.svelte.ts'
  import ChipPart from './view/parts/ChipPart.svelte'
  import WidgetStage from './view/WidgetStage.svelte'

  interface Props {
    panel: Panel
    popups: Popups
    /** 放不下、收起來的小工具。 */
    tucked: readonly string[]
    listOpen: boolean
    onlist: () => void
  }

  let { panel, popups, tucked, listOpen, onlist }: Props = $props()

  // 面板與浮動視窗在開啟時就決定，之後不會更換
  // svelte-ignore state_referenced_locally
  const events = new ViewEvents(panel, popups, useFaderMove())

  const shown = $derived(panel.widgets.filter((widget) => widget.shown))
  const listed = $derived(shown.filter(({ id }) => tucked.includes(id)))
  /** 小工具畫出來的內容。 */
  const bodies = new Map<string, HTMLElement>()
  let more = $state<HTMLElement>()

  const keep = (id: string) => (body: HTMLElement) => {
    bodies.set(id, body)
    return () => bodies.delete(id)
  }

  /** 把小工具的內容暫時放到清單裡。 */
  const borrow = (id: string) => (row: HTMLElement) => {
    const body = bodies.get(id)!
    const slot = body.parentElement!
    row.append(body)
    return () => slot.append(body)
  }
</script>

{#each shown as widget (widget.id)}
  <div class="slot" data-widget={widget.id} data-optional="5">
    <div class="body" role="group" aria-label={widget.name} {@attach keep(widget.id)}>
      {#if 'module' in widget}
        {#key widget.module}<WidgetStage {panel} widget={widget.module} {events} {popups} />{/key}
      {:else}
        <ChipPart ui={{ panel, popups, onerror: () => {} }} part={widget.chip} />
      {/if}
    </div>
  </div>
{/each}
<button
  type="button"
  class="tool more"
  data-more
  hidden
  aria-haspopup="dialog"
  aria-expanded={listOpen}
  title={t('moreWidgets')}
  aria-label={t('moreWidgets')}
  bind:this={more}
  onclick={onlist}>⋯</button
>
{#if listOpen && more}
  <FloatingPanel label={t('moreWidgets')} button={more}>
    <div class="list">
      {#each listed as { id, name } (id)}
        <span title={name}>{name}</span>
        <div class="row" {@attach borrow(id)}></div>
      {/each}
    </div>
  </FloatingPanel>
{/if}

<style>
  .slot {
    display: flex;
    flex: none;
  }

  /* 內容再長也不會擠掉其他小工具；完整的內容由小工具自己提供 */
  .body {
    display: flex;
    align-items: center;
    max-width: 260px;
    height: 24px;
    overflow: hidden;
  }

  button.more {
    flex: none;
    width: auto;
    padding: 0 7px;
    opacity: 1;
  }

  .list {
    display: grid;
    grid-template-columns: minmax(96px, 1fr) minmax(0, auto);
    align-items: center;
    gap: 4px 14px;

    span {
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }
  }

  .row {
    display: flex;
    justify-content: flex-end;
    min-width: 0;

    :global(.body) {
      min-width: 0;
    }
  }
</style>
