<!--
  使用教學：圈出目標，在旁邊說明。暗色層在目標處留洞，可以操作的目標直接點得到。
  目標隨時會移動或消失，所以每次更新畫面都重新量測，有改變才移動。
-->
<script lang="ts">
  import { onMount, tick, untrack } from 'svelte'
  import { locale, t } from '../i18n/index.svelte.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import { Lock } from './lock.ts'
  import { cardWidth, clip, placeCard, ringAround, type Area, type Box } from './place.ts'

  interface Props {
    panel: Panel
    /** 整個面板，位置都相對於它。 */
    root: HTMLElement
    onend: () => void
  }

  let { panel, root, onend }: Props = $props()

  const ORDER = ['fader', 'apps', 'outputs', 'view', 'edit', 'settings'] as const
  type Step = (typeof ORDER)[number]
  /** 可以直接試用的目標；其他的會離開主畫面。 */
  const OPERABLE: ReadonlySet<Step> = new Set<Step>(['fader', 'outputs', 'view'])
  /** 目標連續這麼多次都量不到，就當成不會再出現。 */
  const MISSING_FRAMES = 60

  let wanted = $state<Step>(ORDER[0])
  /** 只有部分排法有切換輸出的地方；教學中途也可能換排法。 */
  let hasOutputs = $state(false)
  let gone = $state.raw<ReadonlySet<Step>>(new Set())
  /** 第一步圈住的推桿。 */
  let faderId = $state<string | null>(null)

  const channels = $derived(panel.groups.flatMap((group) => group.channels))
  const sources = $derived(new Set(channels.filter(({ isMaster }) => !isMaster).map(({ id }) => id)))
  const hasFaders = $derived(sources.size > 0)
  const fader = $derived(channels.find(({ id }) => id === faderId))

  /** 會自動出現推桿的群組；優先選已經有推桿的。 */
  const automatic = $derived.by(() => {
    const { faders, groups } = panel.snapshot
    const listed = (id: string) => !faders[id].master && !groups[faders[id].group].routable
    return (
      panel.groups.find((group) => group.channels.some(({ id }) => listed(id))) ??
      // 不能接收來源的群組，推桿都由插件列出
      panel.groups.find(({ id }) => !groups[id].routable)
    )
  })
  const listed = $derived(automatic?.channels.filter(({ isMaster }) => !isMaster).map(({ id }) => id) ?? [])

  const steps = $derived.by(() => {
    const exists: Record<Step, boolean> = {
      fader: channels.length > 0,
      apps: automatic !== undefined,
      outputs: hasOutputs && hasFaders && panel.groups.length > 1,
      view: true,
      edit: true,
      settings: true,
    }
    return ORDER.filter((step) => exists[step] && !gone.has(step))
  })
  /** 目標消失時，跳到後面第一個還在的。 */
  const step = $derived(steps.find((one) => ORDER.indexOf(one) >= ORDER.indexOf(wanted)) ?? steps.at(-1)!)
  const index = $derived(steps.indexOf(step))
  const isLast = $derived(index === steps.length - 1)

  $effect(() => {
    wanted = step
  })
  $effect(() => {
    const id = automatic?.id
    if (step === 'apps' && id !== undefined) untrack(() => panel.showGroup(id))
  })

  function next() {
    if (isLast) onend()
    else wanted = steps[index + 1]
  }

  const findAll = (selector: string) => [...root.querySelectorAll<HTMLElement>(selector)]

  function targetsOf(step: Step): HTMLElement[] {
    switch (step) {
      case 'fader': {
        const shown = findAll('[data-region] [data-channel]').filter((one) => one.offsetWidth > 0)
        const usable = shown.filter((one) => one.querySelector('[role=slider]:not([aria-disabled=true])'))
        // 總輸出沒有獨奏，排在最前面時也先教其他推桿
        const source = usable.find((one) => sources.has(one.dataset.channel!))
        return [source ?? usable[0] ?? shown[0]].filter(Boolean)
      }
      case 'apps': {
        const own = findAll('[data-region] [data-channel]').filter((one) => listed.includes(one.dataset.channel!))
        return own.length > 0 ? own : findAll('[data-region] .group').slice(0, 1)
      }
      // 展開的清單在外框以外
      case 'outputs':
        return findAll('[data-tour=outputs], [data-tour=outputs] [data-popup]')
      default:
        return findAll(`[data-tour=${step}]`)
    }
  }

  /** 只算捲動區域裡看得到的部分。 */
  function visibleBox(element: HTMLElement): Box | null {
    let box: Box | null = element.getBoundingClientRect()
    for (let at = element.parentElement; box && at && at !== root; at = at.parentElement) {
      if (getComputedStyle(at).overflow !== 'visible') box = clip(box, at.getBoundingClientRect())
    }
    return box
  }

  let shade: HTMLElement
  let ring: HTMLElement
  let card = $state<HTMLElement>()
  let nextButton = $state<HTMLElement>()
  const lock = new Lock()
  let entered: Step | null = null
  let missing = 0
  let last = ''

  function arrange() {
    if (!card) return
    // 排法還在載入時先不判斷，步驟數才不會變來變去
    if (!panel.layoutPending) hasOutputs = root.querySelector('[data-tour=outputs]') !== null
    const targets = targetsOf(step)
    const isNew = entered !== step
    if (isNew) targets[0]?.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    const id = step === 'fader' ? targets[0]?.dataset.channel : undefined
    if (id !== undefined) faderId = id

    const header = root.querySelector('header')!
    lock.update(root, [header, card, shade, ring, ...(OPERABLE.has(step) ? targets : [])])

    const origin = root.getBoundingClientRect()
    const boxes = targets
      .map(visibleBox)
      .filter((box) => box !== null)
      .map(({ left, top, right, bottom }) => ({
        left: left - origin.left,
        top: top - origin.top,
        right: right - origin.left,
        bottom: bottom - origin.top,
      }))
    if (boxes.length === 0) {
      // 樣式還在載入時不算
      if (!panel.stylePending && ++missing > MISSING_FRAMES) gone = new Set([...gone, step])
      return
    }
    missing = 0
    entered = step
    const area: Area = { width: root.clientWidth, height: root.clientHeight, header: header.offsetHeight }
    place(ringAround(boxes, area), area, isNew)
    // 目標或按鈕消失後，焦點不能留在被遮住的地方
    if (isNew || document.activeElement === document.body) nextButton?.focus({ preventScroll: true })
  }

  function place(around: Box, area: Area, isNew: boolean) {
    const key = JSON.stringify([around, area, card!.scrollHeight, locale.current])
    if (key === last && !isNew) return
    const { left, top, right, bottom } = around
    const { width, height, header } = area
    shade.style.clipPath = `path(evenodd, 'M0 ${header}H${width}V${height}H0ZM${left} ${top}H${right}V${bottom}H${left}Z')`
    Object.assign(ring.style, {
      left: `${left}px`,
      top: `${top}px`,
      width: `${right - left}px`,
      height: `${bottom - top}px`,
    })
    card!.style.width = `${cardWidth(around, area)}px`
    const at = placeCard(around, { width: card!.offsetWidth, height: card!.offsetHeight }, area)
    Object.assign(card!.style, { left: `${at.left}px`, top: `${at.top}px`, visibility: 'visible' })
    ring.style.visibility = 'visible'
    last = JSON.stringify([around, area, card!.scrollHeight, locale.current])
  }

  // 換步驟後不等下一次更新畫面就排好；新的卡片在那之前看不到，沒有焦點，這時按 Enter 會沒有作用
  $effect(() => {
    if (card && entered !== null) void tick().then(arrange)
  })

  onMount(() => {
    let frame = requestAnimationFrame(function update() {
      arrange()
      frame = requestAnimationFrame(update)
    })
    return () => {
      cancelAnimationFrame(frame)
      lock.clear()
    }
  })
</script>

{#snippet key(letter: string, does: string)}
  <dt><kbd>{letter}</kbd> {t('tourButton')}</dt>
  <dd>{does}</dd>
{/snippet}

<div class="shade" bind:this={shade}></div>
<div class="ring" bind:this={ring}></div>
{#key step}
  <div
    class="card scroll"
    data-tour-step={step}
    role="dialog"
    aria-labelledby="tour-title"
    aria-describedby="tour-text"
    bind:this={card}
  >
    <h2 id="tour-title">{t(step === 'view' ? 'switchLayout' : `tour.${step}`)}</h2>
    <div id="tour-text">
      {#if step === 'fader'}
        <dl>
          <dt>{t('tourDrag')}</dt>
          <dd>{t('tourDragDoes')}</dd>
          <dt>{t('tourDoubleClick')}</dt>
          <dd>{t('tourDoubleClickDoes')}</dd>
          {#if fader?.muted !== null}{@render key('M', t('tourMute'))}{/if}
          {#if panel.settings.soloButton && fader?.isMaster === false}{@render key('S', t('tourSolo'))}{/if}
        </dl>
      {:else if step === 'edit' && !hasFaders}
        <p>{t('tour.edit.empty')}</p>
      {:else}
        <p>{t(`tour.${step}.body`)}</p>
      {/if}
    </div>
    <div class="actions">
      <span>{index + 1} / {steps.length}</span>
      {#if !isLast}<button type="button" class="skip" onclick={onend}>{t('tourSkip')}</button>{/if}
      {#if index > 0}<button type="button" onclick={() => (wanted = steps[index - 1])}>{t('tourPrevious')}</button>{/if}
      <button type="button" class="primary" bind:this={nextButton} onclick={next}>{t(isLast ? 'done' : 'next')}</button>
    </div>
  </div>
{/key}

<style>
  .shade {
    position: absolute;
    inset: 0;
    z-index: 17;
    background: rgb(6 9 15 / 0.62);
  }

  .ring {
    position: absolute;
    z-index: 18;
    border: 2px solid var(--live);
    border-radius: 10px;
    pointer-events: none;
    visibility: hidden;
    animation: appear 0.16s ease-out;
  }

  .card {
    position: absolute;
    z-index: 19;
    max-height: calc(100% - 54px);
    padding: 14px 16px;
    border: 1px solid var(--popup-line);
    border-radius: 10px;
    background: var(--popup);
    box-shadow: var(--popup-shadow);
    visibility: hidden;
    overflow: auto;
    animation: appear 0.16s ease-out;
  }

  h2 {
    margin: 0 0 6px;
    font-size: 15px;
  }

  p {
    margin: 0;
    color: var(--dim);
    font-size: 13px;
    line-height: 1.55;
  }

  dl {
    font-size: 13px;
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    align-items: center;
    gap: 5px 12px;
    margin: 0;
  }

  dt {
    font-weight: 600;
  }

  dd {
    margin: 0;
    color: var(--dim);
  }

  kbd {
    display: inline-grid;
    place-items: center;
    width: 28px;
    height: 22px;
    margin-right: 2px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--raise);
    font: inherit;
    font-weight: 400;
  }

  .actions {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 14px;

    span {
      margin-right: auto;
      color: var(--dim);
      font-size: 12px;
    }
  }

  .skip {
    border-color: transparent;
    background: none;
    color: var(--dim);

    &:hover {
      color: var(--text);
    }
  }

  @keyframes appear {
    from {
      opacity: 0;
    }
  }
</style>
