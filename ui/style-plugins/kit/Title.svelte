<!--
  推桿的名稱與圖示。空間不足時主程式會在群組加上 data-icons-only，這裡就只留圖示。
  CSS 變數：--title-size 字級，--title-justify 對齊，--title-shrink 能不能縮小。
-->
<script lang="ts">
  import type { Channel, Controls } from '../api.ts'

  let { channel, controls }: { channel: Channel; controls: Controls } = $props()
</script>

<button
  type="button"
  class={['title', channel.titleStyle, { idle: channel.idle, master: channel.master, tall: channel.twoLines }]}
  {@attach controls.title}
>
  <span class="icon" data-title-icon>
    {#if 'image' in channel.icon}
      <img src={channel.icon.image} alt="" draggable="false" />
    {:else}
      <svg viewBox="0 0 24 24" aria-hidden="true"><path d={channel.icon.path} /></svg>
    {/if}
  </span>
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

  .master {
    font-weight: 700;
  }

  /* 按鈕本身在只有圖示時也有 icon 這個 class */
  .title .icon {
    display: flex;
    flex: none;
  }

  svg,
  img {
    flex: none;
    width: var(--icon-size, 20px);
    height: var(--icon-size, 20px);
  }

  img {
    border-radius: 4px;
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

  /* 文字模式平常不顯示圖示；空間不足時整組一起改成只留圖示 */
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
  .title.tall {
    flex-direction: column;
    gap: 0;
    height: 46px;
  }

  .title.tall .text {
    max-width: 100%;
  }

  :global([data-icons-only]) .title.tall {
    height: 28px;
  }

  @container panel (height < 520px) {
    .title.tall {
      --icon-size: 16px;

      height: 36px;
      padding-block: 0;
      line-height: 18px;
    }
  }
</style>
