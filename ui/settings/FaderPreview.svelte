<!--
  卡片裡的推桿預覽，插件頁以外只有這一份：選一支現有的推桿，照它的名稱與顏色畫出來。
  不接受操作，不會影響實際的音量。
-->
<script lang="ts" module>
  /** 選來示範的推桿；換頁後仍是同一支。 */
  let chosen = $state('')
</script>

<script lang="ts">
  import { t } from '../i18n/index.svelte.ts'
  import { MIN_DB } from '../layout/fader.ts'
  import type { AiMark } from '../state/ai-marks.ts'
  import type { Look } from '../state/look.svelte.ts'
  import { MeterBoard } from '../state/meters.ts'
  import type { Panel } from '../state/panel.svelte.ts'
  import type { ChannelView } from '../state/view.ts'
  import type { Preview, PreviewState, ReadyStyle } from '../style-plugins/api.ts'
  import Pick from './parts/Pick.svelte'
  import Row from './parts/Row.svelte'
  import Wide from './parts/Wide.svelte'
  import PreviewStage from './PreviewStage.svelte'

  interface Props {
    panel: Panel
    /** 照哪一個畫面的樣式；沒寫時是主畫面。 */
    look?: Look
    /** 要預覽的樣式；沒寫時照推桿自己的。 */
    style?: ReadyStyle
    /** 樣式宣告的狀態；沒有時是「正常」。 */
    shown?: Preview
    aiMark?: AiMark | null
  }

  let { panel, look = panel.look, style, shown, aiMark = null }: Props = $props()

  const SAMPLE: Omit<ChannelView, 'title' | 'scale' | 'style' | 'styleOptions'> = {
    id: 'preview',
    isMaster: false,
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

  const sample = $derived({ ...SAMPLE, scale: panel.scale, title: t('sampleFader'), style: look.style, styleOptions: look.styleOptionsOf(look.style) })
  const faders = $derived(
    panel.groups.flatMap((group) => group.channels.filter(({ isMaster }) => !isMaster).map((channel) => ({ channel, group }))),
  )
  const choice = $derived(faders.find(({ channel }) => channel.id === chosen) ?? faders[0])
  const options = $derived(
    choice
      ? faders.map(({ channel, group }) => ({ value: channel.id, label: `${channel.title} · ${group.name}` }))
      : [{ value: sample.id, label: sample.title }],
  )

  const changed = (channel: ChannelView, { muted = false, soloed = false, disabled, idle, absent, db }: PreviewState = {}): ChannelView => ({
    ...channel,
    ...(style && { style, styleOptions: look.styleOptionsOf(style) }),
    muted: channel.muted === null ? null : muted,
    soloed,
    silent: muted,
    aiMark: null,
    ...(disabled !== undefined && { enabled: !disabled }),
    ...(idle !== undefined && { idle }),
    ...(absent !== undefined && { missing: absent ? 'removed' : null }),
    ...(db !== undefined && { db, levelNote: '' }),
  })

  const channels = $derived.by((): [fader: ChannelView, master: ChannelView] => {
    const fader = choice ? panel.channelIn(look, choice.channel.id) : sample
    const own = choice?.group.channels.find(({ isMaster }) => isMaster)
    const master = own ? panel.channelIn(look, own.id) : {
      ...sample,
      id: 'preview-master',
      isMaster: true,
      title: t('master'),
      color: '#dfe6f2',
    }
    return [{ ...changed(fader, shown?.fader), aiMark }, changed(master, shown?.master)]
  })
  /** 每個聲道要畫的電平 (dBFS)；內容相同時不重新開始。 */
  const sounds = $derived(
    JSON.stringify(
      channels.flatMap(({ id, lanes }, index) => {
        const { sound = MIN_DB } = (index === 0 ? shown?.fader : shown?.master) ?? {}
        return Array.from({ length: Math.max(...lanes) + 1 }, (_, channel) => ({ id, channel, sound }))
      }),
    ),
  )

  /** 宣告的電平是固定的，不影響實際的音量表。 */
  const demo = new MeterBoard()
  $effect(() => demo.setScale(panel.scale))
  $effect(() => {
    if (!shown) return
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

<Row title={t('demoFader')} note={t('demoNote')}>
  <Pick list label={t('demoFader')} {options} value={choice?.channel.id ?? sample.id} onchange={(id) => (chosen = id)} />
</Row>
<Wide>
  <!-- 閃過的標示要重新建立才會再播一次 -->
  {#key `${shown?.key} ${aiMark?.since}`}
    <PreviewStage {panel} board={shown ? demo : panel.meters} {channels} compact={style !== undefined} />
  {/key}
</Wide>
