<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import type { ChannelView } from '../state/view.ts'
  import Icon from './base/Icon.svelte'

  interface Props {
    channel: ChannelView
    onmenu: (x: number, y: number) => void
    /** 編輯版面時，點名稱改成選取推桿。 */
    onselect?: () => void
    onkeydown?: (event: KeyboardEvent) => void
  }

  let { channel, onmenu, onselect, onkeydown }: Props = $props()

  const MENU_GAP = 4

  const note = $derived(
    channel.missing === 'removed' ? t('removed') : channel.idle ? t('notPlaying') : '',
  )

  function openMenu(event: MouseEvent & { currentTarget: HTMLElement }) {
    event.stopPropagation()
    const box = event.currentTarget.getBoundingClientRect()
    onmenu(box.left, box.bottom + MENU_GAP)
  }
</script>

<button
  type="button"
  class={['title', channel.titleStyle, { idle: channel.idle, master: channel.isMaster, editing: onselect }]}
  title={note ? `${channel.title} · ${note}` : channel.title}
  aria-label={note ? `${channel.title}, ${note}` : channel.title}
  aria-haspopup={onselect ? undefined : 'menu'}
  onclick={onselect ?? openMenu}
  {onkeydown}
>
  <span
    class="icon"
    data-title-icon
    data-default-icon={channel.iconIsDefault ? '' : undefined}
  ><Icon icon={channel.icon} /></span>
  {#if channel.titleStyle !== 'icon'}<span class="text" data-title-text>{channel.title}</span>{/if}
</button>

<style>
  .title {
    display: flex;
    flex-shrink: var(--title-shrink, 1);
    align-items: center;
    justify-content: var(--title-justify, center);
    gap: 5px;
    width: 100%;
    min-width: 0;
    min-height: 28px;
    padding: 2px 0;
    border: 0;
    border-radius: 5px;
    background: none;
    font-size: var(--title-size, 14px);
    font-weight: 600;
    line-height: 22px;
    cursor: context-menu;
  }

  .title:hover {
    background: var(--raise);
  }

  .editing {
    cursor: pointer;
    text-decoration: underline dotted #8a97ad;
    text-underline-offset: 4px;
  }

  /* 只有圖示時沒有文字可以畫底線 */
  .editing.icon,
  :global([data-icons-only]) .editing {
    border-bottom: 1px dotted #8a97ad;
  }

  .master {
    font-weight: 700;
  }

  .icon {
    display: flex;
    flex: none;
  }

  .text {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .idle .text {
    font-style: italic;
  }

  /* 文字模式平常不顯示圖示；空間不足時整個畫面一起改成只留圖示 */
  .title.text .icon {
    display: none;
  }

  :global([data-icons-only]) .title .icon {
    display: flex;
  }

  :global([data-icons-only]) .title .text {
    display: none;
  }

  /* 有推桿同時顯示圖示與文字時，直向整組都用兩行高，才會對齊 */
  :global([data-two-lines]) .title {
    flex-direction: column;
    gap: 0;
    height: 46px;
  }

  :global([data-two-lines]) .title .text {
    max-width: 100%;
  }

  :global([data-icons-only] [data-two-lines]) .title {
    height: 28px;
  }

  @container panel (height < 520px) {
    :global([data-two-lines]) .title {
      --icon-size: 16px;

      height: 36px;
      padding-block: 0;
      line-height: 18px;
    }
  }
</style>
