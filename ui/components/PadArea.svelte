<script lang="ts">
  import type { Snippet } from 'svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { usedRows } from '../layout/pads.ts'
  import type { PadView } from '../state/view.ts'
  import Pad from './Pad.svelte'
  import PadGrid from './PadGrid.svelte'

  interface Props {
    pads: PadView[]
    open: boolean
    /** 選單開著的按鈕。 */
    menuPad: string | null
    ontoggle: () => void
    onpress: (id: string) => void
    onrelease: (id: string) => void
    onmenu: (id: string, anchor: HTMLElement) => void
    /** 編輯版面時，換成可以移動與新增按鈕的格線。 */
    editor?: Snippet
  }

  let { pads, open, menuPad, ontoggle, onpress, onrelease, onmenu, editor }: Props = $props()

  /** 收合後仍要看得出有靜音按鈕啟用中。 */
  const muting = $derived(!open && pads.some((pad) => pad.mutes && (pad.lamp === 'on' || pad.lamp === 'half')))
</script>

<div class={['area', { open }]}>
  <button type="button" class="header" aria-expanded={open} onclick={ontoggle}>
    {t('buttons')}
    {#if muting}<i title={t('mute')}></i>{/if}
    <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 4.5 6 8l3.5-3.5" /></svg>
  </button>
  {#if open && editor}
    {@render editor()}
  {:else if open}
    <PadGrid rows={usedRows(pads)}>
      {#each pads as pad (pad.id)}
        <Pad
          {pad}
          menuOpen={menuPad === pad.id}
          onpress={() => onpress(pad.id)}
          onrelease={() => onrelease(pad.id)}
          onmenu={(anchor) => onmenu(pad.id, anchor)}
        />
      {/each}
    </PadGrid>
  {/if}
</div>

<style>
  .area {
    flex: none;
    margin-top: 8px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--panel);

    &.open {
      padding-bottom: 8px;
    }
  }

  .header {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 6px;
    width: 100%;
    height: 26px;
    min-height: 26px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--dim);
    font-size: 12px;

    &:hover {
      color: var(--text);
    }
  }

  i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--hot);
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
    transition: transform 0.15s;
  }

  .area:not(.open) svg {
    transform: rotate(180deg);
  }

  @container panel (height < 520px) {
    .area {
      margin-top: 6px;

      &.open {
        padding-bottom: 6px;
      }
    }

    .header {
      height: 22px;
      min-height: 22px;
    }
  }
</style>
