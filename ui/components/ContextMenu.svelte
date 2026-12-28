<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import { Confirming } from './confirming.svelte.ts'
  import { placeMenu } from '../layout/popup.ts'
  import type { Jump } from '../state/api.ts'
  import type { MenuView } from '../state/view.ts'
  import Menu from './base/Menu.svelte'

  interface Props {
    menu: MenuView
    x: number
    y: number
    /** 回傳 `confirm` 時留著選單，要再選一次才會執行。 */
    onchoose: (id: string) => Promise<'done' | 'confirm'>
    /** 進入編輯並關閉選單。 */
    onedit: () => void
    /** 跳到看得到目標的畫面並關閉選單。 */
    onjump: (target: Jump) => void
    onclose: () => void
  }

  let { menu, x, y, onchoose, onedit, onjump, onclose }: Props = $props()

  const EDIT = 'edit'

  const confirming = new Confirming()
  let place = $state({ left: 0, top: 0 })

  const sections = $derived([
    ...menu.sections.map(({ heading, items }) => ({
      heading,
      items: items.map((item) => (item.id === confirming.id ? { ...item, label: t('pressAgain') } : item)),
    })),
    { heading: null, items: [{ id: EDIT, label: t('edit'), note: '', kind: 'action' as const, checked: false, enabled: true }] },
  ])

  async function choose(id: string) {
    if (id === EDIT) return onedit()
    const { jump } = menu.sections.flatMap(({ items }) => items).find((item) => item.id === id)!
    if (jump) return onjump(jump)
    if ((await onchoose(id)) === 'done') {
      onclose()
      return
    }
    confirming.start(id)
  }

  function position(element: HTMLElement) {
    const panel = element.offsetParent!
    place = placeMenu(
      x,
      y,
      { width: element.offsetWidth, height: element.offsetHeight },
      { width: panel.clientWidth, height: panel.clientHeight },
    )
    return () => confirming.stop()
  }
</script>

<div class="popup" data-popup style:left="{place.left}px" style:top="{place.top}px" {@attach position}>
  <Menu label={menu.title} {sections} onchoose={choose}>
    {#snippet header()}<div class="title">{menu.title}</div>{/snippet}
  </Menu>
</div>

<style>
  .popup {
    position: absolute;
    display: flex;
    flex-direction: column;
    z-index: 18;
    width: 256px;
    max-height: calc(100% - 16px);
  }

  .title {
    padding: 5px 10px 4px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
