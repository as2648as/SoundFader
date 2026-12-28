<!-- 橫向的一列；折疊的群組只留推桿、數值與按鈕，名稱已經在群組標題 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'
  import Title from '../../../ui/style-plugins/kit/Title.svelte'
  import Buttons from '../shared/Buttons.svelte'
  import type { Kind } from './options.ts'
  import Track from './Track.svelte'

  let { kind, ...props }: FaderStyleProps & { kind: Kind } = $props()

  const { channel, controls } = $derived(props)
  const folded = $derived(channel.place === 'folded' || channel.place === 'line')
</script>

<div
  class={[
    'row',
    props.options.effects,
    {
      compact: channel.place !== 'single',
      folded,
      line: channel.place === 'line',
      master: channel.master,
      solo: channel.soloSpace,
      absent: channel.absent,
      overload: channel.overload,
    },
  ]}
>
  {#if !folded}<div class="title"><Title {channel} {controls} /></div>{/if}
  <div class="fader"><Track {...props} {kind} /></div>
  <div class={['level', { silent: channel.silent }]} {@attach controls.level}>{channel.level}</div>
  <div class="buttons"><Buttons {...props} /></div>
</div>

<style>
  .row {
    --icon-size: 18px;
    --title-justify: flex-start;
    --level-size: 14px;
    --buttons-gap: 4px;
    --buttons-height: 28px;
    --buttons-width: 40px;

    position: relative;
    isolation: isolate;
    display: grid;
    grid-template-columns: var(--title-column, 96px) minmax(0, 1fr) 50px var(--buttons-width);
    align-content: center;
    align-items: center;
    gap: 12px;
    padding: 4px 12px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--panel);

    &.solo {
      --buttons-width: 76px;
    }

    &.master {
      border-color: rgb(223 230 242 / 0.33);
      background: var(--raise);
    }
  }

  .compact {
    --level-size: 12px;
    --buttons-width: 32px;

    grid-template-columns: var(--title-column, 70px) minmax(0, 1fr) 38px var(--buttons-width);
    gap: 6px;
    padding: 0 4px 0 8px;
    border-color: transparent;
    border-radius: 6px;
    background: none;

    &.solo {
      --buttons-width: 58px;
    }

    &.master {
      border-color: transparent;
    }
  }

  .title {
    display: flex;
    align-items: center;
    min-width: 0;
  }

  .level {
    display: grid;
    font-size: var(--level-size);
    line-height: 22px;
    text-align: right;

    &.silent {
      opacity: 0.4;
      filter: saturate(0.2);
    }
  }

  .master .level {
    font-weight: 700;
  }

  .row.absent {
    border-style: dashed;
  }

  .compact.absent {
    border-color: var(--line);
  }

  @container content (max-width: 440px) {
    .row:not(.compact) {
      grid-template-areas: 'title level buttons' 'fader fader fader';
      grid-template-columns: minmax(0, 1fr) 50px var(--buttons-width);
      gap: 4px 8px;
      padding: 6px 8px;
    }

    .row:not(.compact) {
      .title {
        grid-area: title;
      }

      .fader {
        grid-area: fader;
      }

      .level {
        grid-area: level;
      }

      .buttons {
        grid-area: buttons;
      }
    }
  }

  @container card (max-width: 255px) {
    .row {
      --buttons-width: 32px;

      grid-template-areas: 'title level buttons' 'fader fader fader';
      grid-template-columns: minmax(0, 1fr) 44px var(--buttons-width);
      row-gap: 0;
      padding: 4px 4px 4px 8px;

      &.solo {
        --buttons-width: 48px;
      }
    }

    .title {
      grid-area: title;
    }

    .fader {
      grid-area: fader;
      margin: 0 4px;
    }

    .level {
      grid-area: level;
    }

    .buttons {
      grid-area: buttons;
    }
  }

  /* 一列放不下兩顆按鈕；直向的推桿再窄也放得下，所以只有橫向這樣做 */
  @container card (max-width: 200px) {
    .row.solo {
      --buttons-width: 32px;

      .buttons :global(.solo) {
        display: none;
      }
    }
  }

  @container card (max-width: 145px) {
    .row {
      grid-template-areas: 'title buttons' 'fader fader';
      grid-template-columns: minmax(0, 1fr) 28px;
    }

    .level {
      display: none;
    }
  }

  /* 折疊的群組：推桿盡量長，不受上面各種寬度的排列影響 */
  .compact.folded {
    grid-template-areas: none;
    grid-template-columns: minmax(0, 1fr) 38px 40px;
    gap: 6px;
    padding: 0 2px;
    background: none;

    > * {
      grid-area: auto;
      margin: 0;
    }
  }

  @container card (max-width: 220px) {
    .compact.folded:not(.line) {
      grid-template-columns: minmax(0, 1fr) 32px;

      > .level {
        display: none;
      }
    }
  }

  /* 側欄的一行更窄更矮，但仍顯示音量 */
  .compact.folded.line {
    grid-template-columns: minmax(0, 1fr) 34px 30px;

    > .level {
      display: grid;
    }
  }

  @container card (max-width: 145px) {
    .row.compact.folded {
      grid-template-columns: minmax(0, 1fr);
      gap: 4px;
    }
  }

  /* 過載：和直向推桿相同 */
  .row.full {
    transition:
      border-color 0.3s,
      background-color 0.3s;

    &::after {
      content: '';
      position: absolute;
      inset: -1px;
      z-index: -1;
      border: 1px solid var(--hot);
      border-radius: inherit;
      background: rgb(255 93 119 / 0.22);
      opacity: 0;
      pointer-events: none;
      transition: opacity 0.7s ease-in-out;
    }

    .level {
      transition: color 0.7s ease-in-out;
    }

    &.overload {
      &::after {
        opacity: 1;
        transition-duration: 0.4s;
      }

      .level {
        transition-duration: 0.4s;
      }
    }
  }

  .row.subtle.overload {
    border-color: var(--hot);
  }

  .row.overload:not(.off) .level {
    color: var(--hot);
  }
</style>
