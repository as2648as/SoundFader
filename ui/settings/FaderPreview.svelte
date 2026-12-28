<script lang="ts">
  import Segmented from '../components/base/Segmented.svelte'
  import { t } from '../i18n/index.svelte.ts'
  import { MeterBoard } from '../state/meters.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { ChannelView } from '../state/view.ts'
  import PreviewCard from './PreviewCard.svelte'

  interface Props {
    panel: Panel
    /** 顯示靜音與過載，而不是平常的樣子。 */
    overloaded: boolean
  }

  let { panel, overloaded = $bindable() }: Props = $props()

  const SAMPLE: Omit<ChannelView, 'style' | 'styleOptions'> = {
    id: 'preview',
    isMaster: false,
    title: 'SoundFader',
    icon: { kind: 'builtin', name: 'volume-high' },
    iconIsDefault: true,
    titleStyle: 'text',
    color: '#35e0c2',
    db: -6,
    levelNote: '',
    maxDb: 12,
    lanes: [0, 1],
    muted: false,
    soloed: false,
    silent: false,
    enabled: true,
    idle: false,
    pending: false,
    missing: null,
    hidden: false,
    locked: false,
    aiMark: null,
  }
  const OVERLOAD_DB = 3
  const FRAME_MS = 33

  const settings = $derived(panel.settings)
  const channels = $derived.by((): [fader: ChannelView, master: ChannelView] => {
    const { style } = panel
    const look = { style, styleOptions: panel.styleOptionsOf(style) }
    const sample = { ...SAMPLE, ...look }
    const faders = panel.groups.flatMap((group) => group.channels.filter((channel) => !channel.isMaster))
    const fader = faders.find((channel) => !channel.silent) ?? faders[0] ?? sample
    const group = panel.groups.find((group) => group.channels.includes(fader))
    const master = group?.channels.find((channel) => channel.isMaster) ?? {
      ...sample,
      id: 'preview-master',
      isMaster: true,
      title: t('master'),
      color: '#dfe6f2',
    }
    return [
      { ...fader, ...look, muted: fader.muted === null ? null : overloaded, soloed: false, silent: overloaded },
      { ...master, ...look, muted: master.muted === null ? null : false, silent: false },
    ]
  })
  const masterId = $derived(channels[1].id)
  const masterChannels = $derived(Math.max(...channels[1].lanes) + 1)

  $effect(() => {
    if (settings.previewOpen && panel.stylePending) panel.prepareStyles()
  })

  /** 過載的電平是固定的，不影響實際的音量表。 */
  const demo = new MeterBoard()
  $effect(() => {
    if (!overloaded || !settings.previewOpen) return
    const columns = Array.from({ length: masterChannels }, (_, channel) => ({ id: masterId, channel }))
    demo.setTable({ version: 0, columns })
    const frame = new DataView(new ArrayBuffer(4 + columns.length * 4))
    for (const index of columns.keys()) frame.setFloat32(4 + index * 4, OVERLOAD_DB, true)
    const show = () => demo.receive(frame.buffer, performance.now())
    show()
    const timer = setInterval(show, FRAME_MS)
    return () => clearInterval(timer)
  })
</script>

<div class="preview">
  <div class="header">
    <button
      type="button"
      class="toggle"
      aria-expanded={settings.previewOpen}
      onclick={() => panel.updateSettings({ previewOpen: !settings.previewOpen })}
    >
      {t('preview')}
      <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden="true"><path d="M2.5 7.5 6 4l3.5 3.5" /></svg>
    </button>
    {#if settings.previewOpen}
      <Segmented
        label={t('preview')}
        options={[
          { value: 'normal', label: t('previewNormal') },
          { value: 'overload', label: t('previewOverload') },
        ]}
        value={overloaded ? 'overload' : 'normal'}
        onchange={(shown) => (overloaded = shown === 'overload')}
      />
    {/if}
  </div>
  {#if settings.previewOpen && !panel.stylePending}
    {#key overloaded}
      <PreviewCard {panel} board={overloaded ? demo : panel.meters} {channels} showMasterRow={overloaded} />
    {/key}
  {/if}
</div>

<style>
  .preview {
    position: sticky;
    top: 0;
    display: grid;
    gap: 8px;
  }

  .header {
    --segment-height: 28px;

    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 6px;

    :global(.segmented button) {
      padding: 2px 8px;
      font-size: 12px;
    }
  }

  .toggle {
    display: flex;
    align-items: center;
    gap: 6px;
    min-height: 28px;
    margin-left: -4px;
    padding: 0 4px;
    border: 0;
    background: none;
    color: var(--dim);
    font-size: 13px;

    &[aria-expanded='false'] svg {
      rotate: 180deg;
    }
  }

  svg {
    fill: none;
    stroke: currentColor;
    stroke-width: 1.5;
  }

  /* 窄視窗固定在上方，不遮住選項 */
  @container pane (max-width: 440px) {
    .preview {
      order: -1;
      top: -16px;
      z-index: 1;
      gap: 4px;
      margin-inline: -16px;
      padding: 6px 16px;
      border-bottom: 1px solid var(--line);
      background: #141926;
    }
  }
</style>
