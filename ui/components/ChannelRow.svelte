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
    /** 折疊的群組只留這一列，名稱已經在群組標題。 */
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
    'row',
    {
      compact,
      folded,
      master: channel.isMaster,
      solo: look.soloButton,
      idle: channel.idle,
      pending: channel.pending,
      missing: channel.missing,
      hidden: channel.hidden,
      selected: events.edit?.selected === channel.id,
      dragging: events.edit?.dragging === channel.id,
    },
  ]}
  data-channel={channel.id}
  data-row={folded ? undefined : ''}
  data-master={channel.isMaster ? '' : undefined}
  aria-label={channel.title}
  style:--channel={channel.color}
  {@attach (element) => board.overload(() => [channel.id], element)}
>
  {#if channel.aiMark}<AiMark mark={channel.aiMark} />{/if}
  {#if !folded}
    <div class="title">
      {#if events.edit}<Grip {channel} edit={events.edit} horizontal />{/if}
      <ChannelTitle
        {channel}
        onmenu={(x, y) => events.menu(channel.id, x, y)}
        onselect={events.edit && (() => events.edit!.select(channel.id))}
        onkeydown={ontitlekeydown}
      />
    </div>
  {/if}
  <div class="fader"><Fader {channel} {look} {effects} {events} {disabled} {compact} horizontal /></div>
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
  <div class="buttons">
    <MuteSolo
      {channel}
      {events}
      disabled={!channel.enabled}
      soloButton={look.soloButton}
      breathing={effects === 'full'}
    />
  </div>
</section>

<style>
  .row {
    --icon-size: 18px;
    --title-justify: flex-start;
    --level-width: none;
    --level-size: 14px;
    --level-align: right;
    --buttons-gap: 4px;
    --buttons-height: 28px;
    --buttons-width: 40px;
    --extra: 0px;

    position: relative;
    isolation: isolate;
    display: grid;
    grid-template-columns: var(--title-column, 96px) minmax(0, 1fr) 50px var(--buttons-width);
    align-content: center;
    align-items: center;
    gap: 12px;
    min-height: var(--row-height, 56px);
    margin-bottom: 6px;
    padding: 4px 12px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--panel);

    &.solo {
      --buttons-width: 76px;
    }

    &.master {
      min-height: var(--master-row-height, 66px);
      border-color: rgb(223 230 242 / 0.33);
      background: var(--raise);
    }
  }

  .compact {
    --level-size: 12px;
    --buttons-width: 32px;

    grid-template-columns: var(--title-column, 70px) minmax(0, 1fr) 38px var(--buttons-width);
    gap: 6px;
    min-height: var(--row-height, 46px);
    margin: 0;
    padding: 0 4px 0 8px;
    border-color: transparent;
    border-radius: 6px;
    background: none;

    &.solo {
      --buttons-width: 58px;
    }

    &.master {
      min-height: var(--master-row-height, 56px);
      border-color: transparent;
    }
  }

  .title {
    display: flex;
    align-items: center;
    gap: 4px;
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

  .row.missing {
    border-style: dashed;
  }

  .compact.missing {
    border-color: var(--line);
  }

  .row.selected {
    border-color: var(--channel);
  }

  .dragging {
    outline: 2px dashed var(--live);
    outline-offset: -2px;
    opacity: 0.55;
  }

  .row.hidden {
    border: 1px dashed var(--line);
    opacity: 0.5;

    &:is(:hover, :focus-within, .selected) {
      opacity: 0.85;
    }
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
    grid-template-columns: var(--folded-columns, minmax(0, 1fr) 38px 40px);
    gap: 6px;
    min-height: var(--folded-height, 40px);
    padding: 0 2px;
    background: none;

    > * {
      grid-area: auto;
      margin: 0;
    }
  }

  @container card (max-width: 220px) {
    .compact.folded {
      grid-template-columns: var(--folded-columns, minmax(0, 1fr) 32px);

      > .level {
        display: var(--folded-level, none);
      }
    }
  }

  @container card (max-width: 145px) {
    .compact.folded {
      grid-template-columns: minmax(0, 1fr);
      gap: 4px;
    }
  }

  /* 過載：和直向推桿相同 */
  :global([data-effects='full']) .row {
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

  :global([data-effects='subtle']) .row:global([data-overload]) {
    border-color: var(--hot);
  }

  :global([data-effects]:not([data-effects='off'])) .row:global([data-overload]) .level {
    color: var(--hot);
  }
</style>
