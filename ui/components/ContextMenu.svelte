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
  const DONE = 'done'

  const confirming = new Confirming()
  let place = $state({ left: 0, top: 0 })

  const items = $derived(menu.sections.flatMap((section) => section.items))
  /** 正在看勾選清單的項目。 */
  let listing = $state<string | null>(null)
  /** 剛離開的勾選清單，焦點要回到開啟它的項目。 */
  let left = $state<string | null>(null)
  const checklist = $derived(items.find((item) => item.id === listing)?.checklist)
  /** 已經選擇、還不知道有沒有成功的項目。 */
  let chosen = $state<string | null>(null)
  let explained = $state<string | null>(null)

  const sections = $derived(checklist ? [
    { heading: null, items: checklist.items },
    { heading: null, items: [{ id: DONE, label: t('done'), note: '', kind: 'action' as const, checked: false, enabled: true }] },
  ] : [
    ...menu.sections.map(({ heading, items }) => ({
      heading,
      items: items.map((item) => (item.id === confirming.id ? { ...item, label: t('pressAgain') } : item)),
    })),
    { heading: null, items: [{ id: EDIT, label: t('edit'), note: '', kind: 'action' as const, checked: false, enabled: true }] },
  ])

  // 可能不成功的選項等到有結果才關閉；沒有成功又有說明時，留著選單顯示說明
  $effect(() => {
    const item = chosen !== null && items.find(({ id }) => id === chosen)
    if (item === false || item?.waiting) return
    if (item?.mark && !item.checked) {
      explained = chosen
      chosen = null
    } else onclose()
  })

  async function choose(id: string) {
    if (id === EDIT) return onedit()
    if (id === DONE) {
      left = listing
      listing = null
      return
    }
    if (checklist) return void onchoose(id)
    const item = items.find((item) => item.id === id)
    if (item?.jump) return onjump(item.jump)
    if (item?.checklist) {
      explained = null
      listing = id
      return
    }
    if ((await onchoose(id)) === 'confirm') return confirming.start(id)
    if (item?.waiting === undefined) return onclose()
    explained = null
    chosen = id
  }

  function position(element: HTMLElement) {
    const panel = element.offsetParent!
    const update = () => {
      place = placeMenu(
        x,
        y,
        { width: element.offsetWidth, height: element.offsetHeight },
        { width: panel.clientWidth, height: panel.clientHeight },
      )
    }
    update()
    // 換成勾選清單或出現說明後，高度會改變
    const resized = new ResizeObserver(update)
    resized.observe(element)
    return () => {
      resized.disconnect()
      confirming.stop()
    }
  }
</script>

<div class="popup" data-popup style:left="{place.left}px" style:top="{place.top}px" {@attach position}>
  {#key listing}
    <Menu label={menu.title} {sections} {explained} initial={left} onchoose={choose}>
      {#snippet header()}
        <div class="title">{menu.title}</div>
        {#if checklist}<div class="hint">{checklist.hint}</div>{/if}
      {/snippet}
    </Menu>
  {/key}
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

  .hint {
    padding: 0 10px 4px;
    color: var(--dim);
    font-size: 12px;
  }

  .title {
    padding: 5px 10px 4px;
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
