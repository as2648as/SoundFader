<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Action, Option, Pad } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { groupOf } from '../../state/master.ts'
  import { LEVEL_RANGE, usableItems } from '../../state/pad-rules.ts'
  import NumberInput from '../base/NumberInput.svelte'
  import Segmented from '../base/Segmented.svelte'
  import SceneField from './SceneField.svelte'
  import TargetField from './TargetField.svelte'

  interface Props {
    editor: Editor
    action: Action
    mode: Pad['mode']
    /** 找不到目標，例如推桿被刪除。 */
    broken: boolean
    first: boolean
    onchange: (action: Action) => void
    onup: () => void
    onremove: () => void
  }

  let { editor, action, mode, broken, first, onchange, onup, onremove }: Props = $props()

  const { host } = $derived(editor)

  const title = $derived.by(() => {
    switch (action.type) {
      case 'mute':
        return t('mute')
      case 'volume':
        return t('setVolume')
      case 'adjust':
        return t('adjustVolume')
      case 'scene':
        return t('applyScene')
      case 'option':
        return t('setOption')
      case 'switch':
        return t('setSwitch')
      case 'command': {
        const command = host.data().commands[action.command]
        return command ? host.say(command.name) : t('target.missing')
      }
    }
  })

  /** 同名的選項很多，例如每個輸出各有一個，所以加上屬於誰。 */
  function optionName(option: Option): string {
    const owners = option.targets.map((id) => {
      const group = groupOf(host.data(), id)
      return group ? host.groupName(group) : host.channelName(host.data().faders[id])
    })
    const name = host.say(option.name)
    return owners.length > 0 ? `${name} · ${[...new Set(owners)].join('、')}` : name
  }

  /** 按住時沒有辦法再按一次確認，所以不列出有風險的選項。 */
  const options = $derived(
    Object.values(host.data().options).filter(
      (option) =>
        usableItems(option).length > 0 &&
        (mode !== 'hold' || !option.risky || (action.type === 'option' && option.id === action.option)),
    ),
  )

  /** 已經選了隱藏的項目時仍要列出，否則看不出目前選的是什麼。 */
  const items = $derived.by(() => {
    if (action.type !== 'option') return []
    const { item: chosen, option } = action
    return host.data().options[option]?.items.filter(({ id, hidden }) => !hidden || id === chosen) ?? []
  })

  const switchValues = $derived([
    { value: 'on' as const, label: t('switchOn') },
    { value: 'off' as const, label: t('switchOff') },
    ...(mode === 'tap' ? [{ value: 'toggle' as const, label: t('switchToggle') }] : []),
  ])
  const muteValues = $derived([
    { value: 'on' as const, label: t('mute') },
    { value: 'off' as const, label: t('unmute') },
    ...(mode === 'tap' ? [{ value: 'toggle' as const, label: t('switchToggle') }] : []),
  ])
</script>

<section class="card" aria-label={title}>
  <header>
    <b>{title}</b>
    <button type="button" disabled={first} aria-label="{title} ↑" onclick={onup}>↑</button>
    <button type="button" aria-label="{t('remove')} {title}" onclick={onremove}>✕</button>
  </header>
  {#if action.type === 'mute' || action.type === 'volume' || action.type === 'adjust'}
    <TargetField
      {editor}
      label={title}
      type={action.type}
      target={action.target}
      {broken}
      onchange={(target) => onchange({ ...action, target })}
    />
    {#if action.type === 'mute'}
      <Segmented
        stretch
        label={title}
        options={muteValues}
        value={action.value}
        onchange={(value) => onchange({ ...action, value })}
      />
    {:else}
      <span>
        <NumberInput
          label={title}
          value={action.type === 'adjust' ? action.by : action.db === '-inf' ? LEVEL_RANGE.volume[0] : action.db}
          min={LEVEL_RANGE[action.type][0]}
          max={LEVEL_RANGE[action.type][1]}
          step={0.5}
          onchange={(value) =>
            onchange(
              action.type === 'adjust'
                ? { ...action, by: value }
                : { ...action, db: value <= LEVEL_RANGE.volume[0] ? '-inf' : value },
            )}
        /> dB
      </span>
    {/if}
  {:else if action.type === 'scene'}
    <SceneField {editor} label={title} scene={action.scene} onchange={(scene) => onchange({ ...action, scene })} />
  {:else if action.type === 'option'}
    <select
      class={{ broken }}
      aria-label={title}
      value={action.option}
      onchange={(event) => {
        const next = host.data().options[event.currentTarget.value]
        onchange({ type: 'option', option: next.id, item: next.value ?? usableItems(next)[0].id })
      }}
    >
      {#if !(action.option in host.data().options)}<option value={action.option}>{t('target.missing')}</option>{/if}
      {#each options as option (option.id)}<option value={option.id}>{optionName(option)}</option>{/each}
    </select>
    <select
      class={{ broken }}
      aria-label="{title}: {t('optionItem')}"
      value={action.item}
      onchange={(event) => onchange({ ...action, item: event.currentTarget.value })}
    >
      {#if broken}<option value={action.item}>{t('target.missing')}</option>{/if}
      {#each items as item (item.id)}
        <option value={item.id}>{host.say(item.name)}</option>
      {/each}
    </select>
  {:else if action.type === 'switch'}
    <select
      class={{ broken }}
      aria-label={title}
      value={action.switch}
      onchange={(event) => onchange({ ...action, switch: event.currentTarget.value })}
    >
      {#if broken}<option value={action.switch}>{t('target.missing')}</option>{/if}
      {#each Object.values(host.data().switches) as { id, name } (id)}<option value={id}>{host.say(name)}</option>{/each}
    </select>
    <Segmented
      stretch
      label={title}
      options={switchValues}
      value={action.value}
      onchange={(value) => onchange({ ...action, value })}
    />
  {/if}
</section>

<style>
  .card {
    display: grid;
    gap: 8px;
    margin-bottom: 8px;
    padding: 8px;
    border: 1px solid var(--line);
    border-radius: 8px;
  }

  header {
    display: flex;
    align-items: center;
    gap: 4px;

    b {
      flex: 1;
      min-width: 0;
      font-size: 13px;
    }

    button {
      width: 28px;
      min-height: 26px;
      padding: 0;
    }
  }

  select {
    width: 100%;
  }

  .broken {
    border-color: #ffb454;
  }
</style>
