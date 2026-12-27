<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Pad } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { actionsOf, blockedMode, changeMode, MAX_OPTIONS, MIN_OPTIONS, moveUp } from '../../state/pad-rules.ts'
  import Segmented from '../base/Segmented.svelte'
  import SwitchRow from '../base/SwitchRow.svelte'
  import TextInput from '../base/TextInput.svelte'
  import ActionList from './ActionList.svelte'
  import Section from './Section.svelte'

  let { editor, pad }: { editor: Editor; pad: Pad } = $props()

  const MODES = ['tap', 'toggle', 'hold', 'multi'] as const
  const MODE_LABELS = { tap: 'modeTap', toggle: 'modeToggle', hold: 'modeHold', multi: 'modeMulti' } as const
  const MODE_HINTS = {
    tap: 'modeTapHint',
    toggle: 'modeToggleHint',
    hold: 'modeHoldHint',
    multi: 'modeMultiHint',
  } as const
  const BLOCKED_HINTS = { command: 'modeCommandHint', risky: 'modeRiskyHint' } as const

  const options = $derived(editor.host.data().options)
  const blocked = $derived(MODES.map((mode) => blockedMode(actionsOf(pad), mode, options)))
  const reason = $derived(blocked.find((why) => why !== null))

  let chosen = $state(0)
  /** 刪除選項後，原本選的位置可能已經不在。 */
  const index = $derived(Math.min(chosen, pad.options.length - 1))
  const option = $derived(pad.options[index])

  const optionName = (name: string) => name.trim() || t('name.untitled')

  const update = (change: Parameters<Editor['updatePad']>[1]) => void editor.updatePad(pad.id, change)

  function setOptions(next: Pad['options'], select = index) {
    chosen = select
    update({ options: next })
  }
</script>

<Section title={t('padMode')}>
  <Segmented
    stretch
    label={t('padMode')}
    options={MODES.map((mode, at) => ({
      value: mode,
      label: t(MODE_LABELS[mode]),
      disabled: blocked[at] !== null,
    }))}
    value={pad.mode}
    onchange={(mode) => {
      if (mode === pad.mode) return
      chosen = 0
      update(changeMode(pad, mode, [t('optionNumber', { number: 1 }), t('optionNumber', { number: 2 })]))
    }}
  />
  <small>{t(MODE_HINTS[pad.mode])}</small>
  {#if reason}<small>{t(BLOCKED_HINTS[reason])}</small>{/if}
</Section>

{#if pad.mode === 'multi'}
  <Section title={t('whenPressed')}>
    <Segmented
      stretch
      label={t('whenPressed')}
      options={[
        { value: 'menu', label: t('pickMenu') },
        { value: 'next', label: t('pickNext') },
      ]}
      value={pad.pick}
      onchange={(pick) => update({ pick })}
    />
  </Section>
  <Section title={t('padOptions')}>
    <div class="options">
      {#each pad.options as { name }, at (at)}
        <button type="button" aria-pressed={at === index} onclick={() => (chosen = at)}>{optionName(name)}</button>
      {/each}
      {#if pad.options.length < MAX_OPTIONS}
        <button
          type="button"
          onclick={() =>
            setOptions(
              [...pad.options, { name: t('optionNumber', { number: pad.options.length + 1 }), actions: [] }],
              pad.options.length,
            )}
        >
          ＋ {t('addOption')}
        </button>
      {/if}
    </div>
  </Section>
  <Section title={t('optionName')}>
    <div class="line">
      {#key index}
        <TextInput
          label={t('optionName')}
          value={option.name}
          oninput={(name) => setOptions(pad.options.with(index, { ...option, name }))}
        />
      {/key}
      <button
        type="button"
        disabled={index === 0}
        aria-label="{t('optionName')} ↑"
        onclick={() => setOptions(moveUp(pad.options, index), index - 1)}>↑</button
      >
      <button
        type="button"
        disabled={pad.options.length <= MIN_OPTIONS}
        aria-label="{t('remove')} {optionName(option.name)}"
        onclick={() => setOptions(pad.options.filter((_, at) => at !== index), Math.max(0, index - 1))}>✕</button
      >
    </div>
  </Section>
  {#key index}
    <ActionList
      {editor}
      title={t('optionActions', { name: optionName(option.name) })}
      actions={option.actions}
      mode={pad.mode}
      broken={pad.broken.filter((one) => one.option === index).map(({ action }) => action)}
      onchange={(actions) => setOptions(pad.options.with(index, { ...option, actions }))}
      onrisky={() => {}}
    />
  {/key}
{:else}
  <ActionList
    {editor}
    title={t('padActions')}
    actions={pad.actions}
    mode={pad.mode}
    broken={pad.broken.map(({ action }) => action)}
    onchange={(actions) => update({ actions })}
    onrisky={() => update({ confirm: true })}
  />
{/if}

{#if pad.mode === 'tap' && !pad.risky}
  <SwitchRow label={t('padConfirm')} checked={pad.confirm} onchange={(confirm) => update({ confirm })} />
{:else if pad.risky}
  <p>{t('padAlwaysConfirms')}</p>
{/if}

<style>
  .options {
    display: grid;
    gap: 4px;

    button {
      text-align: left;
      overflow: hidden;
      text-overflow: ellipsis;
      white-space: nowrap;
    }

    button[aria-pressed='true'] {
      border-color: var(--live);
      box-shadow: inset 0 0 0 1px var(--live);
    }
  }

  .line {
    display: flex;
    gap: 4px;

    button {
      width: 30px;
      padding: 0;
    }
  }

  p {
    margin: 10px 0 0;
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }
</style>
