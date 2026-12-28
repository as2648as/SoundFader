<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import { clampDb } from '../layout/fader.ts'
  import type { ChannelEvents, ChannelView, Effects, FaderLook } from '../state/view.ts'
  import AiMark from './AiMark.svelte'
  import ChannelTitle from './ChannelTitle.svelte'
  import { useMeters } from './context.ts'
  import { arrowStep } from './edit/drag.ts'
  import Grip from './edit/Grip.svelte'
  import Fader from './Fader.svelte'
  import LevelInput from './LevelInput.svelte'
  import MuteSolo from './MuteSolo.svelte'

  interface Props {
    channel: ChannelView
    look: FaderLook
    effects: Effects
    events: ChannelEvents
    compact?: boolean
    /** 折疊的群組只留這一支。 */
    folded?: boolean
  }

  let { channel, look, effects, events, compact = false, folded = false }: Props = $props()

  const board = useMeters()
  const disabled = $derived(!channel.enabled || channel.db === null)

  /** 編輯版面時，在名稱上按 Alt + 方向鍵調整順序。 */
  function ontitlekeydown(event: KeyboardEvent) {
    const step = arrowStep(event)
    if (!events.edit || !event.altKey || !step || channel.hidden) return
    event.preventDefault()
    events.edit.nudge(channel.id, step)
  }
</script>

<section
  class={[
    'strip',
    {
      compact,
      folded,
      master: channel.isMaster,
      'icon-only': channel.titleStyle === 'icon',
      idle: channel.idle,
      pending: channel.pending,
      missing: channel.missing,
      hidden: channel.hidden,
      selected: events.edit?.selected === channel.id,
      dragging: events.edit?.dragging === channel.id,
    },
  ]}
  data-channel={channel.id}
  data-strip
  aria-label={channel.title}
  style:--channel={channel.color}
  {@attach (element) => board.overload(() => [channel.id], element)}
>
  {#if channel.aiMark}<AiMark mark={channel.aiMark} />{/if}
  {#if events.edit}<Grip {channel} edit={events.edit} />{/if}
  <ChannelTitle
    {channel}
    onmenu={(x, y) => events.menu(channel.id, x, y)}
    onselect={events.edit && (() => events.edit!.select(channel.id))}
    onkeydown={ontitlekeydown}
  />
  <div class={['level', { silent: channel.silent }]}>
    {#if channel.missing === 'unbound'}
      {t('unbound')}
    {:else}
      <LevelInput
        label={channel.title}
        db={channel.db}
        note={channel.levelNote}
        {disabled}
        onchange={(db) => events.level(channel.id, clampDb(db, channel.maxDb))}
      />
    {/if}
  </div>
  <div class="fader"><Fader {channel} {look} {effects} {events} {disabled} {compact} /></div>
  <MuteSolo
    {channel}
    {events}
    disabled={!channel.enabled}
    soloButton={look.soloButton}
    breathing={effects === 'full'}
  />
</section>

<style>
  .strip {
    --title-size: 13px;
    --title-shrink: 0;

    container: strip / inline-size;
    position: relative;
    isolation: isolate;
    display: flex;
    flex: 0 1 108px;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    min-width: 58px;
    padding: 12px 8px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--panel);

    &.icon-only {
      flex-basis: 92px;
    }

    &.master {
      flex-basis: 124px;
      min-width: 72px;
      border-color: rgb(223 230 242 / 0.33);
      background: var(--raise);
    }
  }

  .compact {
    flex-basis: 84px;
    gap: 9px;
    min-width: 54px;
    padding: 12px 4px 10px;

    &.icon-only {
      flex-basis: 76px;
    }

    &.master {
      flex-basis: 100px;
      min-width: 68px;
    }
  }

  .compact.folded {
    flex-basis: 124px;
  }

  .idle {
    opacity: 0.6;
  }

  .pending {
    animation: blink 0.5s infinite alternate;
  }

  @keyframes blink {
    to {
      opacity: 0.25;
    }
  }

  .missing {
    border-style: dashed;
  }

  .strip.selected {
    border-color: var(--channel);
  }

  .dragging {
    outline: 2px dashed var(--live);
    outline-offset: -2px;
    opacity: 0.55;
  }

  .strip.hidden {
    border-style: dashed;
    opacity: 0.5;

    &:is(:hover, :focus-within, .selected) {
      opacity: 0.85;
    }
  }

  .level {
    display: grid;
    place-items: center;
    width: 100%;
    font-size: 15px;
    line-height: 22px;

    &.silent {
      opacity: 0.4;
      filter: saturate(0.2);
    }
  }

  .master .level {
    font-weight: 700;
  }

  .fader {
    flex: var(--fader-flex, 1 1 100px);
    width: 100%;
    height: var(--fader-height, auto);
    min-height: var(--fader-min, 100px);
  }

  @container content (max-width: 500px) {
    .strip:not(.compact) {
      min-width: 60px;
      padding-inline: 3px;
    }
  }

  @container card (max-width: 430px) {
    .strip {
      --title-size: 12px;

      padding-inline: 2px;
    }
  }

  @container panel (height < 520px) {
    .strip {
      --buttons-height: 26px;

      gap: 4px;
      padding-block: 6px;
    }
  }

  /* 過載：完整特效整支泛紅；簡約只有紅框與紅字；關閉時只有音量表變色 */
  :global([data-effects='full']) .strip {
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

    &:global([data-overload]) {
      &::after {
        opacity: 1;
        transition-duration: 0.4s;
      }

      .level {
        transition-duration: 0.4s;
      }
    }
  }

  :global([data-effects='subtle']) .strip:global([data-overload]) {
    border-color: var(--hot);
  }

  :global([data-effects]:not([data-effects='off'])) .strip:global([data-overload]) .level {
    color: var(--hot);
  }
</style>
