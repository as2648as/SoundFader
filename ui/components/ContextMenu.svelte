<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import { Confirming } from './confirming.svelte.ts'
  import { placeMenu } from '../layout/popup.ts'
  import type { Jump } from '../state/api.ts'
  import type { MenuItem, MenuPage, MenuView } from '../state/view.ts'
  import Menu from './base/Menu.svelte'
  import { keepPlaced } from './placed.ts'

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
  const BACK = 'back'

  const confirming = new Confirming()

  const root = $derived(menu.sections.flatMap((section) => section.items))
  /** 依序開啟了哪些項目的頁面。 */
  let path = $state.raw<string[]>([])
  /** 還在的頁面；開啟它的項目不見時退回上一頁。 */
  const trail = $derived.by(() => {
    const pages: { id: string; page: MenuPage }[] = []
    let items = root
    for (const id of path) {
      const page = items.find((item) => item.id === id)?.page
      if (!page) break
      pages.push({ id, page })
      items = page.items
    }
    return pages
  })
  const current = $derived(trail.at(-1))
  const page = $derived(current?.page)
  const items = $derived(page?.items ?? root)
  /** 剛離開的頁面，焦點要回到開啟它的項目。 */
  let left = $state<string | null>(null)
  /** 已經選擇、還不知道有沒有成功的項目。 */
  let chosen = $state<string | null>(null)
  let explained = $state<string | null>(null)

  const button = (id: string, label: string, kind: 'action' | 'back' = 'action') => ({
    heading: null,
    items: [{ id, label, note: '', kind, checked: false, enabled: true }],
  })
  const isWaiting = ({ id }: MenuItem) => id === confirming.id
  /** 在等再按一次的項目；離開清單後，標示在開啟它的那一列。 */
  const marked = (item: MenuItem): MenuItem => {
    if (isWaiting(item)) return { ...item, label: t('pressAgain') }
    return item.page?.items.some(isWaiting) ? { ...item, detail: t('pressAgain') } : item
  }

  const sections = $derived.by(() => {
    if (page?.hint) return [page, button(DONE, t('done'))]
    if (page) return [button(BACK, t('back'), 'back'), { ...page, items: page.items.map(marked) }]
    const all = menu.sections.map((section) => ({ ...section, items: section.items.map(marked) }))
    return menu.single ? all : [...all, button(EDIT, t('edit'))]
  })

  const withPages = (items: readonly MenuItem[]): MenuItem[] => items.flatMap((item) => [item, ...withPages(item.page?.items ?? [])])

  // 可能不成功的選項等到有結果才關閉；沒有成功又有說明時，留著選單顯示說明
  $effect(() => {
    const item = chosen !== null && withPages(root).find(({ id }) => id === chosen)
    if (item === false || item?.waiting) return
    if (item?.mark && !item.checked) {
      explained = chosen
      chosen = null
    } else onclose()
  })

  async function choose(id: string) {
    if (id === EDIT) return onedit()
    if (id === DONE || id === BACK) {
      left = current!.id
      explained = null
      path = trail.slice(0, -1).map((page) => page.id)
      return
    }
    if (page?.hint) return void onchoose(id)
    const item = items.find((item) => item.id === id)
    if (item?.jump) return onjump(item.jump)
    if (item?.page) {
      left = explained = null
      path = [...trail.map((page) => page.id), id]
      return
    }
    if ((await onchoose(id)) === 'confirm') return confirming.start(id)
    if (item?.waiting === undefined) return onclose()
    explained = null
    chosen = id
  }

  // 換頁或出現說明後，高度會改變
  function position(element: HTMLElement) {
    const stop = keepPlaced(element, (size, panel) => placeMenu(x, y, size, panel))
    return () => {
      stop()
      confirming.stop()
    }
  }
</script>

<div class="popup" data-popup {@attach position}>
  {#key current?.id}
    <Menu
      label={menu.title}
      {sections}
      {explained}
      initial={left ?? items.find(({ kind, checked }) => kind === 'radio' && checked)?.id}
      onchoose={choose}
    >
      {#snippet header()}
        <div class="title">{menu.title}</div>
        {#if page?.hint}<div class="hint">{page.hint}</div>{/if}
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
