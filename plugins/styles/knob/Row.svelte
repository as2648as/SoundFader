<!-- 橫向的一列：名稱、旋鈕、目前的聲音、數值與按鈕。折疊的群組沒有名稱 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'
  import Meter from '../../../ui/style-plugins/kit/Meter.svelte'
  import Title from '../../../ui/style-plugins/kit/Title.svelte'
  import Buttons from '../shared/Buttons.svelte'
  import Glow from '../shared/Glow.svelte'
  import Dial from '../../../ui/style-plugins/kit/Dial.svelte'

  let props: FaderStyleProps = $props()

  const { channel, controls, meter } = $derived(props)
</script>

<div
  class={[
    'row',
    channel.place,
    props.options.effects,
    { master: channel.master, solo: channel.soloSpace, absent: channel.absent, overload: channel.overload },
  ]}
>
  <Glow {...props} />
  {#if channel.place === 'single' || channel.place === 'group'}
    <div class="title"><Title {channel} {controls} /></div>
  {/if}
  <Dial {...props} />
  <span class="signal"><Meter {channel} {meter} scale="linear" /></span>
  <div class={['level', { silent: channel.silent }]} {@attach controls.level}>{channel.level}</div>
  <div class="buttons"><Buttons {...props} /></div>
</div>

<style>
  .row {
    --dial: 34px;
    --icon-size: 18px;
    --title-justify: flex-start;
    --buttons-gap: 4px;
    --buttons-height: 28px;
    --buttons-width: 32px;

    position: relative;
    isolation: isolate;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 4px 0 8px;
    border: 1px solid transparent;
    border-radius: 6px;
    font-size: 12px;

    &.solo {
      --buttons-width: 58px;
    }

    &.single {
      --dial: 44px;
      --buttons-width: 40px;

      gap: 12px;
      padding-inline: 12px;
      border-color: var(--line);
      border-radius: 9px;
      background: var(--panel);
      font-size: 14px;

      &.solo {
        --buttons-width: 76px;
      }
    }

    &.folded,
    &.line {
      --buttons-width: 40px;

      padding-inline: 2px;
    }

    &.line {
      --dial: 28px;
      --buttons-width: 30px;
    }

    &.master:is(.single, .group) {
      background: var(--raise);
    }

    &.absent {
      border: 1px dashed var(--line);
    }

    &.subtle.overload {
      border-color: var(--hot);
    }

    :global(.buttons button) {
      border-radius: 14px;
    }
  }

  .title {
    display: flex;
    flex: 0 0 var(--title-column, 70px);
    min-width: 0;
  }

  .signal {
    flex: 1;
    min-width: 0;
    height: 6px;
    border-radius: 3px;
  }

  .level {
    flex: none;
    width: 38px;
    line-height: 22px;
    text-align: right;

    &.silent {
      opacity: 0.4;
      filter: saturate(0.2);
    }
  }

  .single .level {
    width: 50px;
  }

  .master .level {
    font-weight: 700;
  }

  .buttons {
    flex: none;
    width: var(--buttons-width);
  }

  .row.overload:not(.off) .level {
    color: var(--hot);
  }

  /* 放不下時先收起音量表，名稱用剩下的空間 */
  @container content (max-width: 440px) {
    .row.single {
      gap: 6px;
      padding-inline: 8px;

      &.solo {
        --buttons-width: 62px;
      }

      .signal {
        display: none;
      }

      .title {
        flex: 1;
      }

      .level {
        width: 44px;
      }
    }
  }

  @container card (max-width: 300px) {
    .group {
      .signal {
        display: none;
      }

      .title {
        flex: 1;
      }
    }
  }

  /* 只剩名稱、旋鈕與靜音 */
  @container card (max-width: 235px) {
    .row:not(.line) .level {
      display: none;
    }

    .row.solo {
      --buttons-width: 32px;

      .buttons :global(.solo) {
        display: none;
      }
    }
  }
</style>
