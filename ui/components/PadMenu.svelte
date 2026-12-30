<script lang="ts">
  import { untrack } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { placePadMenu } from '../layout/popup.ts'
  import type { Path } from '../state/api.ts'
  import type { PadView } from '../state/view.ts'
  import Menu from './base/Menu.svelte'

  interface Props {
    pad: PadView
    /** 按鈕在面板內的位置。 */
    anchor: { left: number; top: number; width: number; height: number }
    panel: { width: number; height: number }
    onpress: (id: string, at: Path) => void
    onrelease: (id: string) => void
    /** 已經選好，或核心關掉了選單。 */
    onclose: () => void
  }

  let { pad, anchor, panel, onpress, onrelease, onclose }: Props = $props()

  interface List {
    at: Path
    options: string[]
    current: number | null
  }

  const open = $derived<List | null>(pad.menu && { at: pad.menu, options: pad.options, current: pad.current })
  /** 正在按著的清單。選了之後選單就關掉，但要留到放開，才收得到放開，也不會點到下面的東西。 */
  let held = $state.raw<List | null>(null)
  const list = $derived(held ?? open)

  $effect(() => {
    if (!list) untrack(onclose)
  })

  const place = $derived(placePadMenu(anchor, panel))
  const isArmed = (at: Path) => pad.armed?.join() === at.join() && pad.armed.length === at.length
  const sections = $derived([
    {
      heading: null,
      items: (list?.options ?? []).map((label, index) => {
        const armed = isArmed([...list!.at, index])
        return {
          id: String(index),
          label: armed ? t('pressAgain') : label,
          note: '',
          kind: 'radio' as const,
          checked: index === list!.current,
          enabled: true,
          armed,
        }
      }),
    },
  ])

  let heldId = ''
  const press = {
    down: (id: string) => {
      if (!list) return false
      held = list
      heldId = pad.id
      onpress(heldId, [...list.at, Number(id)])
      return true
    },
    up: () => {
      onrelease(heldId)
      // 放開後還會有一次點擊，等它過去才換清單
      setTimeout(() => (held = null))
    },
  }
</script>

{#if list}
  <div
    class={['popup', { chosen: !open }]}
    data-popup
    style:left="{place.left}px"
    style:bottom="{place.bottom}px"
    style:width="{place.width}px"
    style:max-height="{place.maxHeight}px"
  >
    {#key list.at.join()}
      <Menu label={pad.text} {sections} {press} />
    {/key}
  </div>
{/if}

<style>
  .popup {
    --menu-gap: 2px;
    --menu-size: 14px;
    --menu-item: 34px;
    --menu-padding: 5px 12px 5px 8px;

    position: absolute;
    display: flex;
    flex-direction: column;
    z-index: 15;
  }

  .chosen {
    opacity: 0;
  }
</style>
