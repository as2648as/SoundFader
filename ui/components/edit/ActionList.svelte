<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Action, Command, Pad } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { groupsOf } from '../../state/master.ts'
  import { canControl, moveUp } from '../../state/pad-rules.ts'
  import ActionCard from './ActionCard.svelte'
  import Section from './Section.svelte'

  interface Props {
    editor: Editor
    title: string
    actions: Action[]
    mode: Pad['mode']
    /** 找不到目標的是第幾個。 */
    broken: number[]
    onchange: (actions: Action[]) => void
    /** 加入的指令有風險，按下後要再確認一次。 */
    onrisky: () => void
  }

  let { editor, title, actions, mode, broken, onchange, onrisky }: Props = $props()

  const { host } = $derived(editor)
  const data = $derived(host.data())
  const members = $derived(
    (data.groups[host.shownGroup() ?? '']?.faders ?? Object.keys(data.faders)).map((id) => data.faders[id]),
  )
  const options = $derived(
    Object.values(data.options).filter(({ risky, items }) => items.length > 0 && (mode !== 'hold' || !risky)),
  )
  const switches = $derived(Object.values(data.switches))
  const commands: Command[] = $derived(mode === 'tap' ? Object.values(data.commands).filter(({ assignable }) => assignable) : [])

  const COMMAND = 'command:'

  /** 新動作先帶入目前輸出的推桿，多半就是要控制的。 */
  async function create(kind: string): Promise<Action | null> {
    if (kind.startsWith(COMMAND)) return { type: 'command', command: kind.slice(COMMAND.length) }
    const all = [...members, ...Object.values(data.faders)]
    const target = (type: 'mute' | 'volume' | 'adjust', masterFirst: boolean) => {
      const usable = all.filter((fader) => canControl(fader, type))
      const fader = usable.find((one) => one.master === masterFirst) ?? usable[0]
      return fader && { faders: [fader.id] }
    }
    switch (kind) {
      case 'mute': {
        const muted = target('mute', false)
        return muted ? { type: 'mute', target: muted, value: 'on' } : null
      }
      case 'volume': {
        const set = target('volume', true)
        return set ? { type: 'volume', target: set, db: 0 } : null
      }
      case 'adjust': {
        const adjusted = target('adjust', false)
        return adjusted ? { type: 'adjust', target: adjusted, by: -6 } : null
      }
      case 'scene': {
        const scene = data.scenes[0]?.id ?? (await editor.addScene(t('sceneName', { number: 1 })))
        return scene ? { type: 'scene', scene } : null
      }
      case 'option': {
        const option = options.find((one) => groupsOf(data, one).some(({ id }) => id === host.shownGroup())) ?? options[0]
        return { type: 'option', option: option.id, item: option.value ?? option.items[0].id }
      }
      case 'switch':
        return { type: 'switch', switch: switches[0].id, value: 'on' }
    }
    return null
  }

  async function add(select: HTMLSelectElement) {
    const kind = select.value
    select.value = ''
    const action = await create(kind)
    if (!action) return
    onchange([...actions, action])
    if (action.type === 'command' && data.commands[action.command].risky) onrisky()
  }
</script>

<Section {title}>
  {#each actions as action, index (index)}
    <ActionCard
      {editor}
      {action}
      {mode}
      broken={broken.includes(index)}
      first={index === 0}
      onchange={(next) => onchange(actions.with(index, next))}
      onup={() => onchange(moveUp(actions, index))}
      onremove={() => onchange(actions.filter((_, other) => other !== index))}
    />
  {:else}
    <p>{t('noActions')}</p>
  {/each}
  <select aria-label={t('addAction')} onchange={(event) => add(event.currentTarget)}>
    <option value="">＋ {t('addAction')}</option>
    <option value="mute">{t('mute')}</option>
    <option value="volume">{t('setVolume')}</option>
    {#if mode !== 'multi'}<option value="adjust">{t('adjustVolume')}</option>{/if}
    <option value="scene">{t('applyScene')}</option>
    {#if options.length > 0}<option value="option">{t('setOption')}</option>{/if}
    {#if switches.length > 0}<option value="switch">{t('setSwitch')}</option>{/if}
    {#each commands as command (command.id)}
      <option value="{COMMAND}{command.id}">{host.say(command.name)}</option>
    {/each}
  </select>
</Section>

<style>
  p {
    margin: 0 0 8px;
    color: var(--dim);
    font-size: 12px;
  }

  select {
    width: 100%;
  }
</style>
