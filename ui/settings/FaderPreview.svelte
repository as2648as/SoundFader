<!-- 用一支推桿與一支總輸出預覽樣式；要預覽哪些狀態由樣式宣告 -->
<script lang="ts">
  import Segmented from '../components/base/Segmented.svelte'
  import { locale, t } from '../i18n/index.svelte.ts'
  import { textOf } from '../layout/arranging.ts'
  import { MIN_DB } from '../layout/fader.ts'
  import { MeterBoard } from '../state/meters.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { ChannelView } from '../state/view.ts'
  import type { PreviewState, ReadyStyle } from '../style-plugins/api.ts'
  import PreviewCard from './PreviewCard.svelte'

  interface Props {
    panel: Panel
    style: ReadyStyle
    /** 目前的狀態，是樣式的 `previews` 的 `key`；不在裡面時是「正常」。 */
    state: string
  }

  let { panel, style, state = $bindable() }: Props = $props()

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
    operable: true,
    idle: false,
    pending: false,
    missing: null,
    hidden: false,
    locked: false,
    aiMark: null,
  }

  const FRAME_MS = 33

  const settings = $derived(panel.settings)
  const previews = $derived(style.previews ?? [])
  /** 「正常」沒有宣告，用實際的音量。 */
  const shown = $derived(previews.find(({ key }) => key === state))

  const changed = (channel: ChannelView, { muted = false, soloed = false, disabled, idle, absent, db }: PreviewState = {}): ChannelView => ({
    ...channel,
    style,
    styleOptions: panel.styleOptionsOf(style),
    muted: channel.muted === null ? null : muted,
    soloed,
    silent: muted,
    ...(disabled !== undefined && { enabled: !disabled }),
    ...(idle !== undefined && { idle }),
    ...(absent !== undefined && { missing: absent ? 'removed' : null }),
    ...(db !== undefined && { db, levelNote: '' }),
  })

  const channels = $derived.by((): [fader: ChannelView, master: ChannelView] => {
    const sample = { ...SAMPLE, style, styleOptions: {} }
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
    return [changed(fader, shown?.fader), changed(master, shown?.master)]
  })
  /** 每個聲道要畫幾 dB；內容相同時不重新開始。 */
  const sounds = $derived(
    JSON.stringify(
      channels.flatMap(({ id, lanes }, index) => {
        const { sound = MIN_DB } = (index === 0 ? shown?.fader : shown?.master) ?? {}
        return Array.from({ length: Math.max(...lanes) + 1 }, (_, channel) => ({ id, channel, sound }))
      }),
    ),
  )

  /** 宣告的音量是固定的，不影響實際的音量表。 */
  const demo = new MeterBoard()
  $effect(() => {
    if (!shown || !settings.previewOpen) return
    const columns = JSON.parse(sounds) as { id: string; channel: number; sound: number }[]
    demo.setTable({ version: 0, columns })
    const frame = new DataView(new ArrayBuffer(4 + columns.length * 4))
    for (const [index, { sound }] of columns.entries()) frame.setFloat32(4 + index * 4, sound, true)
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
    {#if settings.previewOpen && previews.length > 0}
      <Segmented
        label={t('preview')}
        options={[
          { value: '', label: t('previewNormal') },
          ...previews.map(({ key, name }) => ({ value: key, label: textOf(name, locale.current) })),
        ]}
        value={shown?.key ?? ''}
        onchange={(key) => (state = key)}
      />
    {/if}
  </div>
  {#if settings.previewOpen}
    {#key shown}
      <PreviewCard {panel} board={shown ? demo : panel.meters} {channels} showMasterRow={shown?.master !== undefined} />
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
