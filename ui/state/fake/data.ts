/** 假資料的內容，和模擬頁相同。開發與測試介面時不需要核心與插件。 */
import { DEFAULT_MAX_DB } from '../../layout/fader.ts'
import communicationsIcon from '../../../plugins/windows/icons/communications.svg?raw'
import defaultIcon from '../../../plugins/windows/icons/default.svg?raw'
import spatialIcon from '../../../plugins/windows/icons/spatial.svg?raw'
import { ICONS, type IconName } from '../../components/base/icons.ts'
import type { Locale } from '../../i18n/index.svelte.ts'
import {
  MASTERS,
  type ApiIcon,
  type Command,
  type Fader,
  type Field,
  type Fn,
  type FieldGroup,
  type Group,
  type InfoSection,
  type Module,
  type Option,
  type OptionItem,
  type Pad,
  type Plugin,
  type Remembered,
  type Say,
  type SettingValue,
  type Settings,
  type ShortcutFeature,
  type Source,
} from '../api.ts'

/** 內建的排法與樣式插件；識別碼和正式的相同，才能用同樣的預設值。 */
export const LAYOUTS = 'soundfader.layouts'
export const STYLES = 'soundfader.styles'
export type PluginId = 'matrix' | 'windows' | typeof LAYOUTS | typeof STYLES
export type SourceId = 'mic' | 'sys' | 'chat' | 'web' | 'film' | 'game'

/** 依序是繁中、簡中、日文、英文，模擬插件自己提供的翻譯。 */
type Localized = readonly [string, string, string, string]

const ORDER: readonly Locale[] = ['zh-TW', 'zh-CN', 'ja', 'en']

const TEXTS: Record<PluginId, Record<string, Localized>> = {
  matrix: {
    restart: ['重啟 Matrix 音訊', '重启 Matrix 音频', 'Matrix 音声を再起動', 'Restart Matrix audio'],
    'limit.title': [
      'Matrix 限制了遠端增益',
      'Matrix 限制了远程增益',
      'Matrix がリモートゲインを制限中',
      'Matrix is limiting remote gain',
    ],
    'limit.body': [
      'Matrix 開啟了「Limit Remote Gain to 0dBfs」，所以推桿無法超過 0 dB。 要超過 0 dB，請到 Matrix 的選單關閉這個選項。',
      'Matrix 开启了「Limit Remote Gain to 0dBfs」，所以推子无法超过 0 dB。 要超过 0 dB，请到 Matrix 的菜单关闭这个选项。',
      'Matrix の「Limit Remote Gain to 0dBfs」が有効なため、0 dB を超えられません。 0 dB を超えるには、Matrix のメニューでオフにしてください。',
      '“Limit Remote Gain to 0dBfs” is on in Matrix, so faders cannot go above 0 dB. To go higher, turn this option off in the Matrix menu.',
    ],
    offline: [
      '開啟 VB-Audio Matrix 後會自動連線，設定都會保留。',
      '打开 VB-Audio Matrix 后会自动连接，设置都会保留。',
      'VB-Audio Matrix を起動すると自動で接続します。設定は保持されます。',
      'Open VB-Audio Matrix and it connects automatically. Your faders are kept.',
    ],
    unlimit: ['解除限制', '解除限制', '制限を解除', 'Remove limit'],
    sampleRate: ['取樣率', '采样率', 'サンプルレート', 'Sample rate'],
    buffer: ['緩衝', '缓冲', 'バッファ', 'Buffer'],
    latency: ['緩衝延遲', '缓冲延迟', 'バッファ遅延', 'Buffer latency'],
    latencyValue: ['約 1.3 ms', '约 1.3 ms', '約 1.3 ms', 'About 1.3 ms'],
    latencyNote: [
      '緩衝延遲是一個緩衝區的時間，不是聲音從輸入到輸出的實際延遲。',
      '缓冲延迟是一个缓冲区的时间，不是声音从输入到输出的实际延迟。',
      'バッファ 1 個分の時間で、入力から出力までの実際の遅延ではありません。',
      'The time of one buffer, not the real input-to-output latency.',
    ],
    clock: ['主時脈', '主时钟', 'マスタークロック', 'Master clock'],
    outputs: ['各輸出裝置', '各输出设备', '出力デバイス', 'Output devices'],
    running: ['執行中', '运行中', '動作中', 'Running'],
    stopped: ['未連線', '未连接', '未接続', 'Offline'],
    delay: ['附加延遲 0 ms', '附加延迟 0 ms', '追加遅延 0 ms', 'Added delay 0 ms'],
    summary: ['取樣率與延遲', '采样率与延迟', 'サンプルレートと遅延', 'Sample rate and latency'],
    restartOnReturn: [
      '裝置恢復時自動重啟 Matrix 音訊',
      '设备恢复时自动重启 Matrix 音频',
      'デバイスの復帰時に Matrix のオーディオを自動で再起動',
      'Restart Matrix audio when a device returns',
    ],
    restartOnReturnNote: [
      '裝置重新可用，但 Matrix 沒有恢復使用它時，自動重啟一次，例如螢幕關閉後重新亮起。重啟時所有聲音會短暫中斷。',
      '设备重新可用，但 Matrix 没有恢复使用它时，自动重启一次，例如屏幕关闭后重新亮起。重启时所有声音会短暂中断。',
      '画面の再点灯後など、デバイスが再び使用可能になっても Matrix が使用を再開しない場合に、1 回だけ再起動します。再起動中はすべての音声が一時的に途切れます。',
      'Restarts once if a device is available again but Matrix has not resumed using it, for example after the display turns back on. All audio is briefly interrupted during the restart.',
    ],
    connection: ['變更…', '更改…', '変更…', 'Change…'],
    splitInput: ['輸入', '输入', '入力', 'Input'],
    connectionTitle: ['Matrix 連線設定', 'Matrix 连接设置', 'Matrix の接続設定', 'Matrix connection settings'],
    port: ['連接埠', '端口', 'ポート', 'Port'],
    portNote: [
      '要和 Matrix 的 VBAN-TEXT 設定相同。',
      '要和 Matrix 的 VBAN-TEXT 设置相同。',
      'Matrix の VBAN-TEXT 設定と同じ値にします。',
      'Must match the VBAN-TEXT setting in Matrix.',
    ],
    portUsed: ['這個連接埠不能使用', '这个端口不能使用', 'このポートは使えません', 'This port cannot be used'],
    noReply: ['Matrix 沒有回應', 'Matrix 没有响应', 'Matrix の応答なし', 'No reply from Matrix'],
  },
  [LAYOUTS]: { name: ['基本排法', '基本排法', '基本の配置', 'Basic layouts'] },
  [STYLES]: { name: ['基本樣式', '基本样式', '基本のスタイル', 'Basic styles'] },
  windows: {
    speakers: ['喇叭', '扬声器', 'スピーカー', 'Speakers'],
    headphones: ['耳機', '耳机', 'ヘッドホン', 'Headphones'],
    defaultDevice: ['預設輸出', '默认输出', '既定の出力', 'Default output'],
    communicationsDevice: [
      '預設通訊裝置',
      '默认通讯设备',
      '既定の通信デバイス',
      'Default communications device',
    ],
    followDefault: [
      '通訊裝置跟著預設輸出',
      '通讯设备跟随默认输出',
      '通信デバイスを既定の出力に連動',
      'Change the communications device with the default output',
    ],
    followDefaultNote: [
      '在 SoundFader 變更 Windows 預設輸出時，預設通訊裝置會一併變更。關閉後，兩者各自變更。',
      '在 SoundFader 更改 Windows 默认输出时，默认通讯设备会一并更改。关闭后，两者分别更改。',
      'SoundFader で Windows の既定の出力を変更すると、既定の通信デバイスも同じデバイスに変更します。オフにすると、それぞれ個別に変更します。',
      'Changing the Windows default output in SoundFader also changes the default communications device. When turned off, each is changed separately.',
    ],
    spatial: ['虛擬音效', '虚拟音效', '立体音響', 'Spatial sound'],
    off: ['關閉', '关闭', 'オフ', 'Off'],
    choose: ['選擇要顯示的格式…', '选择要显示的格式…', '表示する形式を選択…', 'Choose which formats to show…'],
    builtin: ['Windows 內建', 'Windows 内置', 'Windows に内蔵', 'Built into Windows'],
    from: ['來自 {app}', '来自 {app}', '{app} が提供', 'From {app}'],
    manufacturer: [
      '僅適用於製造商已授權的電腦',
      '仅适用于制造商已授权的电脑',
      'メーカーがライセンスを取得した PC でのみ利用できます',
      'Only for PCs licensed by their manufacturer',
    ],
    license: ['需要授權', '需要授权', 'ライセンスが必要', 'License required'],
    noLicense: [
      '目前沒有有效的授權，可能已到期或尚未購買。取得授權後，再次選擇即可使用。',
      '目前没有有效的授权，可能已到期或尚未购买。取得授权后，再次选择即可使用。',
      '有効なライセンスがありません。期限切れか、未購入の可能性があります。ライセンスを取得してから、もう一度選択してください。',
      'There is no valid license. It may have expired or not been purchased. Once you have a license, select this format again to use it.',
    ],
    noManufacturer: [
      '此格式需要電腦製造商的授權，這台電腦無法使用。',
      '此格式需要电脑制造商的授权，这台电脑无法使用。',
      'この形式には PC メーカーのライセンスが必要なため、この PC では使用できません。',
      'This format requires a license from the PC manufacturer and cannot be used on this PC.',
    ],
    open: ['開啟 {app}', '打开 {app}', '{app} を開く', 'Open {app}'],
    default: ['Windows 預設輸出', 'Windows 默认输出', 'Windows の既定の出力', 'Windows default output'],
    defaultShort: ['預設', '默认', '既定', 'Default'],
    communications: [
      'Windows 預設通訊裝置',
      'Windows 默认通讯设备',
      'Windows の既定の通信デバイス',
      'Windows default communications device',
    ],
    communicationsShort: ['通訊', '通讯', '通信', 'Calls'],
    output: ['輸出到', '输出到', '出力先', 'Play on'],
    percent: ['Windows 音量 {percent}%', 'Windows 音量 {percent}%', 'Windows の音量 {percent}%', 'Windows volume {percent}%'],
    follow: ['跟隨 Windows 預設', '跟随 Windows 默认', 'Windows の既定に従う', 'Follow Windows default'],
    ownOutput: [
      '「{app}」自行指定了輸出裝置，Windows 無法移動它。請到該程式的音訊設定更改。',
      '“{app}”自行指定了输出设备，Windows 无法移动它。请到该程序的音频设置更改。',
      '「{app}」は出力先を自分で指定しているため、Windows では移動できません。アプリの音声設定で変更してください。',
      '“{app}” picks its own output, so Windows cannot move it. Change it in that app’s audio settings.',
    ],
  },
}

export const say = (plugin: PluginId, key: string, args?: Record<string, string>): Say => ({ key, plugin, args })

export function pluginTexts(plugin: string, language: string): Record<string, string> {
  const index = Math.max(0, ORDER.indexOf(language as Locale))
  return Object.fromEntries(Object.entries(TEXTS[plugin as PluginId]).map(([key, texts]) => [key, texts[index]]))
}

/** 來源的顏色、圖示，以及安靜與大聲時的電平。 */
export const SOURCES: Record<
  SourceId,
  { name: string; color: string; icon: string; channels: number; low: number; high: number }
> = {
  mic: { name: '麥克風', color: '#35e0c2', icon: 'microphone', channels: 1, low: -46, high: -12 },
  sys: { name: 'System', color: '#58a6ff', icon: 'monitor', channels: 2, low: -30, high: -14 },
  chat: { name: 'Chat', color: '#ffb454', icon: 'forum', channels: 2, low: -50, high: -13 },
  web: { name: 'Browser', color: '#ff7ad9', icon: 'web', channels: 2, low: -27, high: -11 },
  film: { name: 'Film', color: '#c792ea', icon: 'desktop-classic', channels: 6, low: -40, high: -10 },
  game: { name: 'Game', color: '#8fd14f', icon: 'gamepad-variant', channels: 8, low: -35, high: -12 },
}

const matrixSource = (id: SourceId): Source => ({
  id,
  plugin: 'matrix',
  name: SOURCES[id].name,
  availability: 'active',
  meters: SOURCES[id].channels,
})

export const matrixSources = () => (['mic', 'sys', 'chat', 'web'] as const).map(matrixSource)

/** 軟體裡還沒有的路由，新增後會先靜音。 */
export const UNROUTED: readonly [group: string, source: SourceId][] = [
  ['phone', 'mic'],
  ['vmic', 'chat'],
  ['vmic', 'web'],
]

const LOADING: Module = { state: 'loading', load: 1, problem: null, items: [] }

export const plugin = (id: PluginId): Plugin => ({
  id,
  name: { matrix: 'Matrix', windows: 'Windows', [LAYOUTS]: say(LAYOUTS, 'name'), [STYLES]: say(STYLES, 'name') }[id],
  version: '0.1.0',
  builtin: true,
  order: ['windows', 'matrix', LAYOUTS, STYLES].indexOf(id),
  enabled: true,
  provides: [id === LAYOUTS ? 'layouts' : id === STYLES ? 'styles' : 'device'],
  state: id === LAYOUTS || id === STYLES ? 'active' : 'connected',
  layouts: id === LAYOUTS ? LOADING : null,
  styles: id === STYLES ? LOADING : null,
  widgets: null,
  reason: null,
  warning: false,
  listed: id === 'matrix' || id === 'windows',
  searching: false,
  ...NO_PAGE,
})

/** 停用時在畫面裡執行的能力。 */
export const NO_MODULE: Module = { state: 'disabled', load: null, problem: null, items: [] }

/** 插件沒有執行時的設定頁。 */
export const NO_PAGE = { software: null, summary: null, info: [], settings: [], window: false, refused: null }

/** 離線時不顯示舊的數字，但設定仍可以更改。 */
export function matrixPage(
  online: boolean,
  values: Record<string, SettingValue>,
  outputs: { name: string; slot: string; running: boolean }[],
) {
  const text = (key: string) => say('matrix', key)
  const row = (name: string, value: Say, note: Say | null = null) => ({ name: text(name), note, value: online ? value : '—', detail: null })
  const info: InfoSection[] = [
    {
      title: null,
      rows: [
        row('sampleRate', '48 kHz'),
        row('buffer', '64 samples'),
        row('latency', text('latencyValue'), text('latencyNote')),
        row('clock', 'Topping DAC'),
      ],
      note: null,
    },
    {
      title: text('outputs'),
      rows: outputs.map(({ name, slot, running }) => ({
        name,
        note: slot,
        value: text(online && running ? 'running' : 'stopped'),
        detail: online && running ? text('delay') : null,
      })),
      note: null,
    },
  ]
  const settings: FieldGroup[] = [
    {
      title: null,
      button: null,
      fields: [
        {
          id: 'restartOnReturn',
          name: text('restartOnReturn'),
          note: text('restartOnReturnNote'),
          type: 'switch',
          value: (values.restartOnReturn as boolean | undefined) ?? false,
        },
      ],
    },
    {
      title: text('connectionTitle'),
      button: text('connection'),
      fields: [
        {
          id: 'port',
          name: text('port'),
          note: text('portNote'),
          type: 'number',
          value: (values.port as number | undefined) ?? 6980,
          min: 1,
          max: 65535,
          step: 1,
          unit: null,
        },
      ],
    },
    {
      title: null,
      button: null,
      fields: [
        {
          id: 'split.ASIO64A.IN',
          name: 'USB Audio ASIO',
          note: text('splitInput'),
          type: 'split',
          value: values['split.ASIO64A.IN'] ?? '',
          size: 8,
          auto: '1,3-4',
        },
      ],
    },
  ]
  const icon = 'M1.5 8h2.5l2-5 3.5 10 2-5h3'
  const summary = { name: text('summary'), value: online ? '48 kHz · 1.3 ms' : '—', icon, note: null, action: null, hidden: true }
  return { ...NO_PAGE, software: 'VB-Audio Matrix Coconut 2.0.3.0', summary, info, settings }
}

/** 外部插件：每一種設定各一個。 */
export const externalPage = (values: Record<string, SettingValue>) => ({
  ...NO_PAGE,
  software: 'Mixer 2.0',
  window: true,
  settings: [
    {
      title: null,
      button: null,
      fields: [
        { id: 'paused', name: '暫停電平', note: null, type: 'switch', value: values.paused ?? false },
        {
          id: 'speed',
          name: '電平速度',
          note: null,
          type: 'choice',
          value: values.speed ?? 'normal',
          items: [
            { id: 'normal', name: '一般' },
            { id: 'fast', name: '快' },
          ],
        },
        {
          id: 'gain',
          name: '前級增益',
          note: '每 0.25 dB 一格',
          type: 'number',
          value: values.gain ?? 0,
          min: -1,
          max: 1,
          step: 0.25,
          unit: 'dB',
        },
        { id: 'name', name: '引擎名稱', note: null, type: 'text', value: values.name ?? 'Demo', maxLength: 40 },
      ] as Field[],
    },
  ],
})

export const windowsPage = (device: string, communications: string, values: Record<string, SettingValue>) => ({
  ...NO_PAGE,
  settings: [
    {
      title: null,
      button: null,
      fields: [
        {
          id: 'followDefault',
          name: say('windows', 'followDefault'),
          note: say('windows', 'followDefaultNote'),
          type: 'switch',
          value: values.followDefault ?? true,
        },
      ],
    },
  ] satisfies FieldGroup[],
  info: [
    {
      title: null,
      rows: [
        { name: say('windows', 'defaultDevice'), note: null, value: device, detail: null },
        { name: say('windows', 'communicationsDevice'), note: null, value: communications, detail: null },
      ],
      note: null,
    },
  ],
})

export const SOFTWARE_MAX: Record<PluginId, number> = { matrix: 24, windows: 0, [LAYOUTS]: 0, [STYLES]: 0 }

export const fader = (
  id: string,
  group: string,
  plugin: PluginId,
  source: SourceId,
  db: number,
  change: Partial<Fader> = {},
): Fader => ({
  id,
  group,
  plugin,
  master: false,
  name: null,
  defaultNames: [SOURCES[source].name],
  color: SOURCES[source].color,
  icon: { builtin: SOURCES[source].icon },
  title: null,
  style: null,
  ownLook: false,
  db,
  display: null,
  range: { min: '-inf', max: Math.min(DEFAULT_MAX_DB, SOFTWARE_MAX[plugin]), software: SOFTWARE_MAX[plugin] },
  maxDb: null,
  mute: false,
  solo: false,
  silent: false,
  enabled: true,
  availability: 'active',
  hidden: false,
  listed: true,
  slot: null,
  source,
  kinds: [source],
  removable: false,
  channels: 2,
  heldBy: null,
  guarded: false,
  flyout: { hidden: change.hidden ?? false },
  path: 'direct',
  effects: [],
  ...change,
})

interface Section {
  groups: Group[]
  faders: Fader[]
}

type GroupRow = [id: string, name: Say, icon: string, db: number]

function section(plugin: PluginId, groups: GroupRow[], faders: Fader[]): Section {
  const masters = groups.map(([id, , icon, db]) =>
    fader(id, id, plugin, 'mic', db, {
      master: true,
      defaultNames: [],
      color: '#dfe6f2',
      icon: { builtin: icon },
      source: null,
      kinds: [MASTERS],
    }),
  )
  return {
    groups: groups.map(([id, name, icon]) => ({
      id,
      plugin,
      name: null,
      defaultName: name,
      icon: { builtin: icon },
      hidden: false,
      folded: false,
      layoutData: {},
      flyout: { hidden: false, folded: false, faders: [] },
      listed: true,
      availability: 'active',
      online: true,
      faders: [...faders.filter((f) => f.group === id).map((f) => f.id), id],
      routable: plugin === 'matrix',
    })),
    faders: [...faders, ...masters],
  }
}

export function matrixSection(): Section {
  const routes: [group: string, source: SourceId, db: number][] = [
    ['dac', 'mic', -12],
    ['dac', 'sys', -6],
    ['dac', 'chat', 0],
    ['dac', 'web', -9],
    ['win', 'mic', -14],
    ['win', 'sys', -8],
    ['win', 'chat', -3],
    ['win', 'web', -10],
    ['vmic', 'mic', 3],
    ['vmic', 'sys', -20],
    ['phone', 'sys', -6],
    ['phone', 'chat', -2],
    ['phone', 'web', -8],
  ]
  return section(
    'matrix',
    [
      ['dac', 'Topping DAC', 'volume-high', 0],
      ['win', '螢幕', 'volume-high', -6],
      ['vmic', '虛擬麥克風', 'volume-high', 0],
      ['phone', '手機', 'volume-high', -3],
    ],
    routes.map(([group, source, db], index) =>
      fader(`f${index + 1}`, group, 'matrix', source, db, { mute: group === 'vmic' && source === 'sys' }),
    ),
  )
}

const APPS: Record<string, [color: string, icon: IconName]> = {
  Chrome: ['#3b82f6', 'web'],
  Spotify: ['#1fa855', 'music'],
  Steam: ['#2b4a78', 'desktop-classic'],
  OBS: ['#565d6b', 'record-circle'],
  Discord: ['#6b6cf0', 'forum'],
  Game: ['#d9532f', 'gamepad-variant'],
}

/** 示範用的程式圖示；正式程式由插件讀取程式本身的圖示。 */
function appIcon(name: string) {
  const [color, icon] = APPS[name]
  const background = `<rect width="32" height="32" rx="8" fill="${color}"/>`
  const symbol = `<path transform="translate(5.2 5.2) scale(.9)" fill="#fff" d="${ICONS[icon]}"/>`
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">${background}${symbol}</svg>`
}

export function windowsSection(): Section {
  const apps: [id: string, group: string, source: SourceId, name: string, db: number, change?: Partial<Fader>][] = [
    ['w1', 'ws', 'web', 'Chrome', -6],
    ['w2', 'ws', 'sys', 'Spotify', -10],
    ['w3', 'ws', 'web', 'Steam', 0, { availability: 'idle' }],
    ['w4', 'ws', 'sys', 'OBS', -2, { hidden: true }],
    ['w5', 'ws2', 'chat', 'Discord', -3],
    ['w6', 'ws2', 'sys', 'Game', -4, { availability: 'idle' }],
    ['w7', 'ws2', 'web', 'Steam', 0, { availability: 'idle' }],
    ['w8', 'ws3', 'web', 'Steam', 0, { availability: 'idle' }],
  ]
  return section(
    'windows',
    [
      ['ws', say('windows', 'speakers'), 'volume-high', -4],
      ['ws2', say('windows', 'headphones'), 'headphones', -8],
      ['ws3', 'VBMatrix In 1', 'volume-high', -4],
    ],
    apps.map(([id, group, source, name, db, change]) => {
      const icon: ApiIcon = { plugin: 'windows', id: name }
      return fader(id, group, 'windows', source, db, { defaultNames: [name], source: name, icon, ...change })
    }),
  )
}

/** 12 個輸出時另外加入的群組；名稱長短比照實際使用的電腦。 */
export function extraSections(): Section[] {
  return [
    section(
      'matrix',
      [
        ['m1', 'ASIO4ALL v2', 'speaker', 0],
        ['m2', 'Matrix Out 2', 'volume-high', 0],
        ['m3', 'Matrix Out 3', 'volume-high', 0],
      ],
      [fader('f14', 'm2', 'matrix', 'sys', -6), fader('f15', 'm3', 'matrix', 'chat', -6)],
    ),
    section(
      'windows',
      [
        ['ws4', 'VBMatrix In 3 (VB-Audio Matrix VAIO)', 'volume-high', -4],
        ['ws5', 'VBMatrix In 4 (VB-Audio Matrix VAIO)', 'volume-high', -4],
      ],
      [],
    ),
  ]
}

/** 1、2、6、8 聲道的來源接到 8 聲道的輸出；另一個輸出只接了前四個。 */
export function surround(): Section & { sources: Source[] } {
  const row = (id: string, group: string, source: SourceId, channels: number) =>
    fader(id, group, 'matrix', source, -6, { channels })
  const { groups, faders } = section(
    'matrix',
    [
      ['theater', '環繞喇叭', 'speaker', 0],
      ['recorder', '錄音', 'record-circle', 0],
    ],
    [
      row('s1', 'theater', 'mic', 1),
      row('s2', 'theater', 'sys', 2),
      row('s3', 'theater', 'film', 6),
      row('s4', 'theater', 'game', 8),
      row('s5', 'recorder', 'sys', 2),
      row('s6', 'recorder', 'film', 4),
    ],
  )
  const wired: Record<string, number> = { theater: 8, recorder: 4 }
  return {
    groups,
    faders: faders.map((item) => (item.master ? { ...item, channels: wired[item.id] } : item)),
    sources: [matrixSource('film'), matrixSource('game')],
  }
}

/** 12 個輸出時，原有的群組改用裝置名稱與圖示。 */
export const DEVICE_NAMES: Record<string, [name: string, icon: IconName]> = {
  dac: ['Topping USB Audio Device', 'headphones'],
  win: ['XV272U (NVIDIA High Definition Audio)', 'monitor'],
  vmic: ['Matrix Out 1', 'microphone'],
  phone: ['VBAN Out 1', 'cellphone'],
  ws: ['XV272U (NVIDIA High Definition Audio)', 'monitor'],
  ws2: ['VBMatrix In 1 (VB-Audio Matrix VAIO)', 'volume-high'],
  ws3: ['VBMatrix In 2 (VB-Audio Matrix VAIO)', 'volume-high'],
}

export const TWELVE_OUTPUTS = ['m1', 'dac', 'win', 'vmic', 'm2', 'm3', 'phone', 'ws', 'ws2', 'ws3', 'ws4', 'ws5']

/** 和 Windows 插件相同的檔案。 */
const OPTION_ICONS: Record<string, string> = { default: defaultIcon, communications: communicationsIcon, spatial: spatialIcon }

/** 插件圖示的內容；`icon` 是代號。 */
export const pluginIcon = (icon: string) => OPTION_ICONS[icon] ?? appIcon(icon)

const iconFor = (id: string) => ({ plugin: 'windows', id })

/** 插件宣告的選項；沒寫的和協定的預設相同。 */
export type Declared = Pick<Option, 'id' | 'plugin' | 'name' | 'value' | 'targets'> &
  Partial<Omit<Option, 'items'>> & { items: (Pick<OptionItem, 'id' | 'name'> & Partial<OptionItem>)[] }

export const createOption = ({ items, ...option }: Declared): Option => ({
  pending: false,
  inTitle: false,
  shortName: null,
  icon: null,
  accent: false,
  displaySet: null,
  moves: false,
  owned: option.targets.length > 0,
  risky: false,
  enabled: true,
  ...option,
  items: items.map((item) => ({ shortName: null, off: false, hidden: false, listed: true, note: null, state: 'usable' as const, mark: null, group: null, ...item })),
})

export function windowsOptions({ groups, faders }: Section): Option[] {
  const option = (id: string, name: string, targets: string[], items: Declared['items'], change: Partial<Omit<Option, 'items'>>) =>
    createOption({ id: `windows/${id}`, plugin: 'windows', name: say('windows', name), items, value: null, targets, ...change })
  const item = (id: string, name: Say, group: string | null = null) => ({ id, name, group })
  const devices = groups.map((group) => item(group.id, group.defaultName, group.id))
  return [
    ...groups.map((group) =>
      option(
        `spatial-${group.id}`,
        'spatial',
        [group.id],
        [
          { ...item('off', say('windows', 'off')), off: true },
          { ...item('sonic', 'Windows Sonic for Headphones'), shortName: 'Windows Sonic', note: say('windows', 'builtin') },
          { ...item('dolby', 'Dolby Atmos for Headphones'), shortName: 'Dolby Atmos', note: say('windows', 'from', { app: 'Dolby Access' }) },
        ],
        { value: 'off', inTitle: true, icon: iconFor('spatial'), displaySet: { id: 'windows/formats', label: say('windows', 'choose') } },
      ),
    ),
    ...[
      // 沒有另外指定輸出的程式跟著換過去
      { id: 'default', value: 'ws', icon: iconFor('default'), accent: true, moves: true },
      { id: 'communications', value: 'ws2', icon: iconFor('communications') },
    ].map(({ id, ...change }) =>
      option(
        id,
        id,
        [],
        devices,
        { ...change, shortName: say('windows', `${id}Short`) },
      ),
    ),
    ...faders
      .filter((app) => !app.master)
      .map((app) =>
        option(`output-${app.id}`, 'output', [app.id], [item('follow', say('windows', 'follow')), ...devices], {
          value: app.group === 'ws' ? 'follow' : app.group,
          moves: true,
        }),
      ),
  ]
}

/** 另外安裝的虛擬音效格式；製造商才能授權的預設不列出。 */
export const extraFormats = (): OptionItem[] =>
  ([
    ['dts', 'DTS Headphone:X', 'DTS Headphone:X', true],
    ['speakers', 'Dolby Atmos for built-in speakers', 'Dolby Atmos', false],
    ['ultra', 'DTS:X Ultra', 'DTS:X Ultra', false],
  ] as const).map(([id, name, shortName, listed]) => ({
    id,
    name,
    shortName,
    off: false,
    hidden: !listed,
    listed,
    note: listed ? say('windows', 'from', { app: 'DTS Sound Unbound' }) : say('windows', 'manufacturer'),
    state: 'usable' as const,
    mark: null,
    group: null,
  }))

/** 開啟提供格式的 App。 */
export const formatCommands = (): Command[] =>
  Object.entries(FORMAT_APPS).map(([item, app]) => ({
    id: `windows/open-${item}`,
    plugin: 'windows',
    name: say('windows', 'open', { app }),
    risky: false,
    assignable: true,
    hold: false,
    enabled: true,
  }))
const FORMAT_APPS: Record<string, string> = { dts: 'DTS Sound Unbound', dolby: 'Dolby Access' }

/** 沒有授權時的標示；製造商的授權不能在 App 裡取得。 */
export const licenseMark = (item: string): OptionItem['mark'] => ({
  label: say('windows', 'license'),
  note: say('windows', item === 'dts' || item === 'dolby' ? 'noLicense' : 'noManufacturer'),
  command: FORMAT_APPS[item] ? { id: `windows/open-${item}`, name: say('windows', 'open', { app: FORMAT_APPS[item] }) } : null,
})

const PAD_TEXTS: Record<string, Localized> = {
  micall: ['麥克風全部靜音', '麦克风全部静音', 'マイクを全ミュート', 'Mute all mics'],
  outall: ['所有輸出靜音', '所有输出静音', '全出力をミュート', 'Mute all outputs'],
  restart: TEXTS.matrix.restart,
  listen: ['聆聽模式', '聆听模式', 'リスニング', 'Listening mode'],
  talk: ['按住說話', '按住说话', '押して話す', 'Push to talk'],
  meeting: ['開會模式', '会议模式', '会議モード', 'Meeting'],
}

const MODES: [name: Localized, db: number, muted: boolean][] = [
  [['日常', '日常', 'ふだん', 'Everyday'], 0, false],
  [['會議', '会议', '会議', 'Meeting'], 0, true],
  [['夜間', '夜间', '夜間', 'Night'], -20, false],
]

/** 使用者取的名稱不會翻譯；按鈕文字依語言換，只為了和模擬頁各語言的畫面相同。 */
export const padText = (id: string, locale: Locale): string | undefined => PAD_TEXTS[id]?.[ORDER.indexOf(locale)]

export const pad = (id: string, x: number, y: number, locale: Locale, change: Partial<Pad>): Pad => ({
  id,
  x,
  y,
  w: 2,
  h: 1,
  text: padText(id, locale) ?? '',
  style: { size: 14, bold: false, italic: false, align: 'center', color: null, background: null },
  function: { type: 'set', until: 'stay', items: [] },
  lamp: 'none',
  mutes: false,
  current: null,
  label: null,
  menu: null,
  armed: null,
  wait: null,
  enabled: true,
  needs: { person: false, hold: false, confirm: false, menu: false },
  problems: [],
  shortcut: null,
  ...change,
})

const mute = (kind: string): Fn => ({ type: 'set', until: 'press', items: [{ kind, mute: true }] })

export const defaultPads = (locale: Locale): Pad[] => [
  pad('micall', 0, 0, locale, { function: mute('mic') }),
  pad('outall', 2, 0, locale, { function: mute(MASTERS) }),
  pad('restart', 4, 0, locale, { function: { type: 'command', command: 'matrix/restart' } }),
  pad('listen', 6, 0, locale, {
    function: {
      type: 'choose',
      choices: MODES.map(([name, db, muted]) => ({
        name: name[ORDER.indexOf(locale)],
        function: { type: 'set', until: 'stay', items: [{ faders: ['dac'], db }, { faders: ['f4'], mute: muted }] },
      })),
    },
  }),
]

export const talkPad = (locale: Locale) =>
  pad('talk', 0, 1, locale, { function: { type: 'set', until: 'release', items: [{ faders: ['f9'], mute: false }] } })

export const meetingPad = (locale: Locale) =>
  pad('meeting', 2, 1, locale, {
    function: { type: 'set', until: 'press', items: [{ faders: ['f4'], mute: true }, { faders: ['f2'], db: -20 }] },
  })

const blockedFeatures: Record<string, ShortcutFeature['blocked']> = { undo: 'window', mute: 'pointer', solo: 'pointer', reload: 'window' }
const shortcutFeature = (id: string, name: ShortcutFeature['name'], keys: string | null = null, fixed = false) => ({
  id,
  name,
  default: keys,
  fixed,
  /** 和按鍵無關，這個功能在其他程式中沒有意義。 */
  blocked: blockedFeatures[id] ?? null,
})

/** 可以用快捷鍵執行的功能，和核心的清單相同。 */
export const FEATURES: Omit<ShortcutFeature, 'keys' | 'global' | 'problem'>[] = [
  ...['edit', 'undo', 'settings', 'window', 'mute', 'solo'].map((id) =>
    shortcutFeature(id, { key: `shortcut.${id}` }, id === 'undo' ? 'Ctrl+KeyZ' : null)),
  ...Array.from({ length: 9 }, (_, index) =>
    shortcutFeature(`layout${index + 1}`, { key: 'shortcut.layout', args: { number: index + 1 } })),
  shortcutFeature('reload', { key: 'shortcut.reload' }, 'Ctrl+KeyR', true),
]

export const DEFAULT_SETTINGS: Settings = {
  language: 'system',
  startWithWindows: false,
  startHidden: false,
  closeToTray: true,
  alwaysOnTop: false,
  popup: 'needed',
  aiMark: 'flash',
  updateMode: 'ask',
  betaUpdates: false,
  logUsage: false,
  layout: `${LAYOUTS}/list`,
  layoutOptions: {},
  widgets: {},
  widgetOptions: {},
  sizes: { sidebar: null, padRow: null },
  background: {
    source: 'solid',
    layers: { content: -25, card: -25, button: -35 },
    mica: { blur: 60, dim: 80, saturation: 100 },
    acrylic: { blur: 0, dim: 65, saturation: 100 },
    image: { blur: 0, dim: 65, saturation: 100 },
    place: { fit: 'fill', zoom: 100, x: 50, y: 50 },
  },
  accent: '#35e0c2',
  style: `${STYLES}/inside`,
  styleOptions: {},
  flyout: `${LAYOUTS}/flyout`,
  flyoutOptions: {},
  flyoutStyle: `${STYLES}/inside`,
  flyoutStyleOptions: {},
  soloButton: true,
  step: 1,
  fineStep: 0.5,
}

export const DEFAULT_REMEMBERED: Remembered = { seen: ['tour'], folded: [], flyout: { folded: [] }, image: null }
