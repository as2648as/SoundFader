<!-- 按下時可以做的事：常見的用途，以及插件提供的指令、選項與開關 -->
<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fn } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { COMMON_USES, commonUse, optionsFor, optionUse, switchUse } from '../../state/pad-rules.ts'

  interface Props {
    editor: Editor
    /** `name` 是新按鈕的文字。 */
    onuse: (fn: Fn, name: string) => void
  }

  let { editor, onuse }: Props = $props()

  const NAMES = {
    mute: 'use.mute',
    talk: 'use.talk',
    volume: 'use.volume.text',
    several: 'use.several.text',
    capture: 'use.capture.text',
    choose: 'use.choose.text',
    sequence: 'use.sequence.text',
    wait: 'use.wait.text',
  } as const

  const { host } = $derived(editor)
  const data = $derived(host.data())
  const pluginName = (id: string) => host.say(data.plugins[id]?.name ?? '')

  interface Use {
    id: string
    title: string
    note: string
    name: string
    make: () => Fn
  }

  const provided = $derived.by((): Use[] => {
    const options = optionsFor(data, host.shownGroup())
    const names = options.map(({ name }) => host.say(name))
    return [
      ...Object.values(data.commands).filter(({ assignable }) => assignable).map(({ id, plugin, name }) => ({
        id: `command ${id}`,
        title: host.say(name),
        note: t('commandOf', { plugin: pluginName(plugin) }),
        name: host.say(name),
        make: (): Fn => ({ type: 'command', command: id }),
      })),
      ...options.map((option, index) => ({
        id: `option ${option.id}`,
        // 同名的才需要寫出屬於誰
        title: names.indexOf(names[index]) === names.lastIndexOf(names[index]) ? names[index] : host.padTexts.option(option),
        note: t('optionOf', { plugin: pluginName(option.plugin) }),
        name: names[index],
        make: () => optionUse(option, (item) => host.say(item.shortName ?? item.name)),
      })),
      ...Object.values(data.switches).map(({ id, plugin, name }) => ({
        id: `switch ${id}`,
        title: host.say(name),
        note: t('switchOf', { plugin: pluginName(plugin) }),
        name: host.say(name),
        make: () => switchUse(id),
      })),
    ]
  })
  const uses = $derived<Use[]>([
    ...COMMON_USES.map((use) => ({
      id: use,
      title: t(`use.${use}`),
      note: t(`use.${use}.note`),
      name: t(NAMES[use]),
      make: () => commonUse(use, data, host.shownGroup(), [t('optionEveryday'), t('optionMeeting'), t('optionNight')]),
    })),
    ...provided,
  ])
</script>

<div class="uses">
  {#each uses as { id, title, note, name, make } (id)}
    <button type="button" data-use onclick={() => onuse(make(), name)}>{title}<small>{note}</small></button>
  {/each}
</div>

<style>
  .uses {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 5px;
  }

  button {
    padding: 7px 10px;
    font-weight: 600;
    text-align: left;
    overflow-wrap: anywhere;
  }

  small {
    display: block;
    margin-top: 2px;
    color: var(--dim);
    font-size: 12px;
    font-weight: 400;
    line-height: 1.35;
  }

  @container content (max-width: 640px) {
    .uses {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
</style>
