<script lang="ts">
  import { onDestroy } from 'svelte'
  import App from '../../App.svelte'
  import Main from '../../Main.svelte'
  import ColorPicker from '../../components/base/ColorPicker.svelte'
  import Field from '../../components/base/Field.svelte'
  import IconPicker from '../../components/base/IconPicker.svelte'
  import Segmented from '../../components/base/Segmented.svelte'
  import Stepper from '../../components/base/Stepper.svelte'
  import SwitchRow from '../../components/base/SwitchRow.svelte'
  import type { Settings, SummaryPlace } from '../api.ts'
  import { Panel } from '../panel.svelte.ts'
  import { Scenery } from '../scenery.svelte.ts'
  import { FakeCore, type Scenario } from './core.ts'
  import { FakeScenery } from './scenery.ts'

  const bare = new URLSearchParams(location.search).has('bare')
  const core = new FakeCore(navigator.languages)
  const panel = new Panel({
    connection: core,
    languages: navigator.languages,
    nextFrame: (run) => requestAnimationFrame(run),
    now: () => performance.now(),
  })
  // 截圖比對需要固定的音量，要在開始接收前設定
  if (window.stillLevels) core.holdLevels(window.stillLevels)
  onDestroy(panel.start())

  const source = new FakeScenery()
  const scenery = new Scenery(source)

  // 測試直接操作假核心
  window.fakeScenery = source
  window.fakeCore = core
  window.panel = panel

  let note = $state('')
  const windowOnly = () => (note = '視窗按鈕只在正式程式有作用')
  const controls = $state({
    maximized: false,
    closing: false,
    minimize: windowOnly,
    toggleMaximize: windowOnly,
    close: () => {
      const { closeToTray, trayNoticeShown } = panel.settings
      if (closeToTray && !trayNoticeShown) controls.closing = true
      else controls.leave(closeToTray ? 'tray' : 'quit')
    },
    leave: (how: 'tray' | 'quit') => {
      note = how
      window.left = how
    },
  })

  let active = $state<Scenario>({ ...core.scenario })
  const scenarios: [keyof Scenario, string, (on: boolean) => void][] = [
    ['offline', 'Matrix 離線', (on) => core.setOffline(on)],
    ['windows', '接入 Windows 音效', (on) => core.setWindows(on)],
    ['unplugged', '拔除裝置', (on) => core.setUnplugged(on)],
    ['hot', '音量過載', (on) => core.setHot(on)],
    ['limited', 'Matrix 限制增益', (on) => core.setLimited(on)],
    ['padFails', '按鈕動作失敗', (on) => core.fail(on)],
  ]

  type Choices<T extends string> = { value: T; label: string }[]
  const LANGUAGES: Choices<Settings['language']> = [
    { value: 'system', label: '跟隨系統' },
    { value: 'zh-TW', label: '繁中' },
    { value: 'zh-CN', label: '简中' },
    { value: 'ja', label: '日文' },
    { value: 'en', label: 'EN' },
  ]
  const STYLES: Choices<Settings['faderStyle']> = [
    { value: 'split', label: '分開' },
    { value: 'meterInside', label: '音量表在內' },
    { value: 'meterFirst', label: '音量表為主' },
  ]
  const KNOBS: Choices<Settings['knob']> = [
    { value: 'glass', label: '薄玻璃片' },
    { value: 'line', label: '細光線' },
    { value: 'arrows', label: '兩側箭頭' },
  ]
  const CHANNELS: Choices<Settings['meterChannels']> = [
    { value: 'merged', label: '合併' },
    { value: 'split', label: '各聲道分開' },
  ]
  const TITLES: Choices<NonNullable<Settings['title']>> = [
    { value: 'text', label: '文字' },
    { value: 'icon', label: '圖示' },
    { value: 'both', label: '兩者' },
  ]
  const AI_MARKS: Choices<Settings['aiMark']> = [
    { value: 'flash', label: '閃三下' },
    { value: 'tag', label: '只有標籤' },
    { value: 'none', label: '不標示' },
  ]
  const EFFECTS: Choices<Settings['effects']> = [
    { value: 'full', label: '完整' },
    { value: 'subtle', label: '簡約' },
    { value: 'off', label: '關' },
  ]
  const SUMMARY: Choices<SummaryPlace> = [
    { value: 'off', label: '不顯示' },
    { value: 'lamp', label: '指示燈旁' },
    { value: 'group', label: '群組標題' },
  ]
  const ACCENTS = ['#35e0c2', '#58a6ff', '#a78bfa', '#ff7ad9', '#ffb454', '#8fd14f']

  const first = $derived(panel.selectedGroup?.channels[0])
</script>

{#if bare}
  <Main {panel} {scenery} {controls} />
{:else}
  <div class="page">
    <div class="scenarios">
      <b>模擬情境</b>
      {#each scenarios as [key, label, run] (key)}
        <button
          type="button"
          aria-pressed={active[key]}
          onclick={() => {
            run(!core.scenario[key])
            active = { ...core.scenario }
          }}>{label}</button
        >
      {/each}
      <button type="button" onclick={() => core.addManyOutputs()}>12 個輸出</button>
      <button type="button" onclick={() => core.addSurround()}>多聲道</button>
      <button type="button" onclick={() => core.propose()}>AI 提出變更</button>
      <button type="button" onclick={() => core.offerUpdate('9.9.9', '- 新功能\n- 修正問題')}>有新版</button>
      <button type="button" onclick={() => core.addTalkPad()}>加入「按住說話」</button>
      <button type="button" onclick={() => location.reload()}>重設</button>
      <span role="status">{note}</span>
    </div>
    <div class="window">
      <App
        {panel}
        {scenery}
        {controls}
      />
    </div>
    {#if panel.ready}
      {@render options(panel.settings)}
    {/if}
  </div>
{/if}

{#snippet choice<T extends string>(
  label: string,
  options: Choices<T>,
  value: T,
  onchange: (value: T) => void,
  explanation?: string,
)}
  <Field {label} note={explanation} group>
    <Segmented {label} {options} {value} {onchange} />
  </Field>
{/snippet}

{#snippet options(settings: Settings)}
  <aside class="scroll">
    {@render choice('語言', LANGUAGES, settings.language, (language) => panel.updateSettings({ language }))}
    {@render choice('推桿樣式', STYLES, settings.faderStyle, (faderStyle) => panel.updateSettings({ faderStyle }))}
    {@render choice('推桿帽', KNOBS, settings.knob, (knob) => panel.updateSettings({ knob }), '音量表為主時固定用細線')}
    {@render choice('音量表聲道', CHANNELS, settings.meterChannels, (to) => panel.updateSettings({ meterChannels: to }))}
    {@render choice('推桿標題', TITLES, settings.title ?? 'text', (title) => panel.updateSettings({ title }))}
    {@render choice('狀態特效', EFFECTS, settings.effects, (effects) => panel.updateSettings({ effects }), '過載與靜音時看得出來')}
    {@render choice('AI 改動標示', AI_MARKS, settings.aiMark, (aiMark) => panel.updateSettings({ aiMark }))}
    {@render choice('Hz 與延遲', SUMMARY, settings.summaries.matrix ?? 'off', (to) => panel.updateSettings({ summaries: { matrix: to } }))}
    <SwitchRow label="顯示刻度" checked={settings.ticks} onchange={(ticks) => panel.updateSettings({ ticks })} />
    <SwitchRow
      label="顯示獨奏按鈕 (S)"
      checked={settings.soloButton}
      onchange={(soloButton) => panel.updateSettings({ soloButton })}
    />
    <SwitchRow
      label="總覽自動決定每列幾組"
      checked={settings.columns === null}
      onchange={(automatic) => panel.updateSettings({ columns: automatic ? null : 2 })}
    />
    {#if settings.columns !== null}
      <Field label="總覽每列幾組" group>
        <Stepper
          label="總覽每列幾組"
          value={settings.columns}
          canDecrease={settings.columns > 1}
          canIncrease={settings.columns < 4}
          onstep={(direction) => panel.updateSettings({ columns: settings.columns! + direction })}
        />
      </Field>
    {/if}
    <Field label="輔助色" group>
      <ColorPicker
        label="輔助色"
        customLabel="自訂顏色"
        colors={ACCENTS}
        value={settings.accent}
        onchange={(accent) => panel.updateSettings({ accent })}
      />
    </Field>
    {#if first}
      <h2>「{first.title}」的圖示</h2>
      <IconPicker
        label="圖示"
        value={first.icon.kind === 'builtin' ? first.icon.name : null}
        onchange={(icon) => core.setIcon(first.id, icon)}
      />
    {/if}
  </aside>
{/snippet}

<style>
  .page {
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    grid-template-columns: minmax(0, 1fr) 380px;
    gap: 12px;
    height: 100%;
    padding: 12px;
    background: #1b2233;
  }

  .scenarios {
    display: flex;
    flex-wrap: wrap;
    grid-column: 1 / -1;
    align-items: center;
    gap: 8px;

    button[aria-pressed='true'] {
      border-color: var(--live);
      background: #24443f;
    }
  }

  .window {
    min-width: 400px;
    max-width: 100%;
    min-height: 520px;
    max-height: 100%;
    border: 1px solid rgb(255 255 255 / 0.14);
    border-radius: 10px;
    overflow: hidden;
    resize: both;
  }

  aside {
    padding: 0 12px 12px;
    border: 1px solid var(--popup-line);
    border-radius: 10px;
    background: var(--popup);
    font-size: 13px;
    overflow: auto;

    :global(button) {
      padding-inline: 8px;
    }
  }

  h2 {
    margin: 20px 0 8px;
    font-size: 13px;
  }

  @media (max-width: 860px) {
    .page {
      grid-template-columns: minmax(0, 1fr);
      grid-auto-rows: minmax(0, 40%);
    }
  }
</style>
