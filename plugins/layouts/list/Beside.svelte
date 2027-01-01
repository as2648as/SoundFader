<!-- 浮在主畫面上的一個輸出：釘選時點清單裡其他的輸出，就開在那一列旁邊 -->
<script lang="ts">
  import { fromAction } from 'svelte/attachments'
  import type { CardsPart, GroupState, Host } from '../../../ui/layout-plugins/view.ts'

  interface Props {
    host: Host
    group: GroupState
    /** 清單；捲動時跟著那一列移動。 */
    list: HTMLElement
    /** 清單在哪一邊。 */
    side: 'left' | 'right'
    onclose: () => void
  }

  let { host, group, list, side, onclose }: Props = $props()

  const WIDTH = 360
  const MARGIN = 8

  /** 高度照內容，所以不看區域有多高。固定橫向，才不會因為推桿多就變寬。 */
  const LAYOUT: CardsPart['layout'] = {
    look: () => ({ form: 'rows' }),
    arrange: ({ area, groups }) => {
      const height = groups[0]?.forms.rows!.natural.height ?? 0
      return { height, boxes: Object.fromEntries(groups.map(({ id }) => [id, { x: 0, y: 0, width: area.width, height, form: 'rows' }])) }
    },
  }

  /** 上緣對齊那一列，碰到主畫面的邊緣就往內移。 */
  function place(card: HTMLElement) {
    const id = group.id
    const area = card.offsetParent as HTMLElement
    const update = () => {
      const row = list.querySelector(`[data-output="${CSS.escape(id)}"]`)
      if (!row) return
      const top = row.getBoundingClientRect().top - area.getBoundingClientRect().top
      Object.assign(card.style, {
        [side]: `${list.offsetWidth + MARGIN}px`,
        width: `${Math.min(WIDTH, area.clientWidth - list.offsetWidth - 2 * MARGIN)}px`,
        maxHeight: `${area.clientHeight - 2 * MARGIN}px`,
      })
      card.style.top = `${Math.max(MARGIN, Math.min(top, area.clientHeight - card.offsetHeight - MARGIN))}px`
    }
    const observer = new ResizeObserver(update)
    for (const one of [card, area, list, ...list.children]) observer.observe(one)
    list.addEventListener('scroll', update)
    return () => {
      observer.disconnect()
      list.removeEventListener('scroll', update)
    }
  }
</script>

<div
  class={['beside', side]}
  data-beside
  role="group"
  aria-label={group.name}
  {@attach place}
  {@attach fromAction(host.parts.cards, () => ({ groups: [group.id], layout: LAYOUT, options: {}, onclose }))}
  {@attach fromAction(host.parts.scroll, () => ({}))}
></div>

<style>
  .beside {
    --panel: #1a2130;

    position: absolute;
    z-index: 6;
    border-radius: 9px;
    background: #1a2130;
    box-shadow:
      0 0 0 1px #4a5670,
      0 12px 36px rgb(0 0 0 / 0.67);
    overflow: hidden auto;
    animation: appear 0.12s ease-out;

    &.right {
      --from: 6px;
    }
  }

  @keyframes appear {
    from {
      opacity: 0;
      translate: var(--from, -6px) 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .beside {
      animation: none;
    }
  }
</style>
