<script lang="ts">
  import type { LampView } from '../state/view.ts'
  import LampDot from './LampDot.svelte'

  let { lamp }: { lamp: LampView } = $props()

  const tipId = $derived(`lamp-tip-${lamp.id}`)
</script>

<!-- 說明只靠滑鼠或焦點顯示，所以燈號要能取得焦點 -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<span
  class="lamp {lamp.state}"
  role="img"
  tabindex="0"
  title={lamp.detail ? undefined : lamp.label}
  aria-label={lamp.label}
  aria-describedby={lamp.detail ? tipId : undefined}
>
  <LampDot state={lamp.state} />
  <span class="name">{lamp.name}</span>
</span>
{#if lamp.detail}
  <div class="tip" role="tooltip" id={tipId}>
    <b>{lamp.label}</b>
    {lamp.detail}
  </div>
{/if}

<style>
  .lamp {
    display: inline-flex;
    flex: none;
    align-items: center;
    gap: 6px;
    cursor: default;
  }

  .name {
    line-height: 1;
    text-box: trim-both cap alphabetic;
  }

  .bad {
    color: var(--text);
  }

  .warning {
    color: #ffd08a;
  }

  .tip {
    position: absolute;
    bottom: 49px;
    left: 10px;
    z-index: 16;
    width: min(320px, calc(100% - 20px));
    padding: 11px 14px;
    border: 1px solid var(--popup-line);
    border-radius: 9px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    font-size: 13px;
    line-height: 1.55;
    white-space: pre-line;
    opacity: 0;
    visibility: hidden;
    translate: 0 4px;
    transition:
      opacity 0.15s,
      translate 0.15s,
      visibility 0.15s;
    pointer-events: none;

    b {
      display: block;
      margin-bottom: 3px;
      color: #ffd066;
    }
  }

  .lamp:is(:hover, :focus) + .tip {
    opacity: 1;
    visibility: visible;
    translate: 0 0;
  }

  @container panel (max-width: 440px) {
    .name {
      display: none;
    }
  }
</style>
