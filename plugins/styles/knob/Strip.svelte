<!-- 直向的一支 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'
  import Title from '../../../ui/style-plugins/kit/Title.svelte'
  import Buttons from '../shared/Buttons.svelte'
  import Glow from '../shared/Glow.svelte'
  import Dial from '../../../ui/style-plugins/kit/Dial.svelte'

  let props: FaderStyleProps = $props()

  const { channel, controls } = $derived(props)
</script>

<div
  class={[
    'strip',
    props.options.effects,
    { compact: channel.place !== 'single', master: channel.master, absent: channel.absent, overload: channel.overload },
  ]}
>
  <Glow {...props} />
  <Title {channel} {controls} />
  <Dial {...props} />
  <div class={['level', { silent: channel.silent }]} {@attach controls.level}>{channel.level}</div>
  <Buttons {...props} />
</div>

<style>
  .strip {
    --dial: 100px;
    --title-size: 13px;
    --title-shrink: 0;
    --buttons-height: 28px;

    container: strip / inline-size;
    position: relative;
    isolation: isolate;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 10px 12px 12px;
    border: 1px solid var(--line);
    border-radius: 14px;
    background: var(--panel);

    &.compact {
      --dial: 80px;

      gap: 6px;
      padding: 8px 8px 10px;
    }

    &.master {
      background: var(--raise);
    }

    &.absent {
      border-style: dashed;
    }

    &.subtle.overload {
      border-color: var(--hot);
    }

    :global(.buttons button) {
      border-radius: 14px;
    }
  }

  .level {
    --level-width: 64px;

    width: 100%;
    font-size: 15px;
    line-height: 26px;
    text-align: center;

    &.silent {
      opacity: 0.4;
      filter: saturate(0.2);
    }
  }

  .strip.overload:not(.off) .level {
    color: var(--hot);
  }

  @container content (max-width: 500px) {
    .strip:not(.compact) {
      padding-inline: 3px;
    }
  }

  @container card (max-width: 430px) {
    .strip.compact {
      padding-inline: 2px;
    }
  }

  @container panel (height < 520px) {
    .strip,
    .strip.compact {
      gap: 2px;
      padding-block: 4px 6px;
    }
  }
</style>
