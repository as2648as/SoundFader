<!-- 音量表是一格一格的燈，推桿的位置用一條線或一個圓點標示 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../ui/style-plugins/api.ts'
  import Title from '../../ui/style-plugins/kit/Title.svelte'

  let { channel, controls, meter, options }: FaderStyleProps = $props()

  /** 折疊的群組橫向時，名稱已經在群組標題。 */
  const isTitled = $derived(!channel.horizontal || channel.place === 'single' || channel.place === 'group')
</script>

<div class={['blocks', { horizontal: channel.horizontal, master: channel.master, absent: channel.absent, overload: channel.overload }]}>
  {#if isTitled}<div class="title"><Title {channel} {controls} /></div>{/if}
  <div class={['level', { silent: channel.silent }]} {@attach controls.level}>{channel.level}</div>
  <div class={['fader', { silent: channel.silent }]} {@attach controls.fader}>
    <span class="lamps"><span class="cover" {@attach meter.cover}></span></span>
    {#if options.zero}<span class="zero" style:--at={channel.zero}></span>{/if}
    <span class={['marker', options.marker, { lit: channel.hovered || channel.dragging }]} style:--at={channel.position}></span>
  </div>
  <div class="buttons">
    {#if channel.hasMute}<button type="button" class={{ mute: channel.muted }} {@attach controls.mute}>M</button>{/if}
    {#if channel.hasSolo}<button type="button" class={['only', { solo: channel.soloed }]} {@attach controls.solo}>S</button>{/if}
  </div>
</div>

<style>
  .blocks {
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 8px 6px;
    border: 1px solid var(--line);
    border-radius: 4px;
    background: var(--panel);
    text-align: center;
  }

  .horizontal {
    --title-justify: flex-start;

    flex-direction: row;
    align-items: center;
    padding: 2px 6px;
    text-align: right;
  }

  .master {
    background: var(--raise);
  }

  .absent {
    border-style: dashed;
  }

  /* 過載時一定要看得出來 */
  .overload {
    border-color: var(--hot);
  }

  .overload .level {
    color: var(--hot);
  }

  .horizontal .title {
    flex: 0 1 var(--title-column, 70px);
    min-width: 0;
  }

  .level {
    flex: none;
    min-width: 42px;
  }

  .silent {
    opacity: 0.4;
  }

  /* 拖曳的行程是扣掉 padding 的長度，標記在兩端才不會超出去 */
  .fader {
    position: relative;
    flex: 1;
    min-width: 40px;
    min-height: var(--fader-min, 60px);
    padding: 6px 0;
  }

  .horizontal .fader {
    display: flex;
    align-items: center;
    align-self: stretch;
    min-height: 26px;
    padding: 0 6px;
  }

  .lamps {
    position: relative;
    display: block;
    width: 24px;
    height: 100%;
    margin: auto;
    background: linear-gradient(0deg, #1fae8f 50%, #d9c84a 67%, #ff5d77 77%);
    mask: repeating-linear-gradient(0deg, #000 0 5px, transparent 5px 7px);
  }

  .horizontal .lamps {
    width: 100%;
    height: 14px;
    margin: 0;
    background: linear-gradient(90deg, #1fae8f 50%, #d9c84a 67%, #ff5d77 77%);
    mask: repeating-linear-gradient(90deg, #000 0 5px, transparent 5px 7px);
  }

  .cover {
    position: absolute;
    inset: 0;
    background: #262d3d;
  }

  .marker,
  .zero {
    position: absolute;
    bottom: calc(6px + (100% - 12px) * var(--at));
    left: 50%;
    width: 40px;
    height: 3px;
    background: var(--channel);
    translate: -50% 50%;
  }

  .zero {
    width: 32px;
    height: 1px;
    background: var(--dim);
  }

  .horizontal .marker,
  .horizontal .zero {
    bottom: 50%;
    left: calc(6px + (100% - 12px) * var(--at));
    width: 3px;
    height: 24px;
  }

  .horizontal .zero {
    width: 1px;
    height: 20px;
  }

  .marker.dot {
    left: calc(50% + 18px);
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }

  .horizontal .marker.dot {
    bottom: calc(50% + 11px);
    left: calc(6px + (100% - 12px) * var(--at));
  }

  .marker.lit {
    filter: brightness(1.4);
  }

  .buttons {
    display: flex;
    gap: 4px;
  }

  .horizontal .buttons {
    flex: none;
    width: 56px;
  }

  button {
    flex: 1;
    min-width: 0;
    min-height: 26px;
    padding: 0;
  }

  .mute {
    background: var(--hot);
    color: #23040a;
  }

  .solo {
    background: var(--solo);
    color: #241a02;
  }

  /* 太窄時先收起數值與獨奏，其他的才放得下 */
  @container card (max-width: 235px) {
    .horizontal .level,
    .horizontal .only {
      display: none;
    }
  }
</style>
