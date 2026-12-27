<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import { isFree } from '../../layout/pads.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import { MIN_OPTIONS, optionTemplate, templates, type Template, type TemplateName, usableItems } from '../../state/pad-rules.ts'

  let { editor, x, y }: { editor: Editor; x: number; y: number } = $props()

  const ROWS = 4
  const DEFAULT_WIDTH = 2
  const LABELS = {
    blank: 'padBlank',
    multi: 'modeMulti',
    meeting: 'padMeeting',
    talk: 'padTalk',
    duck: 'padDuck',
    night: 'padNight',
  } as const
  const MODE_LABELS = { tap: 'modeTap', toggle: 'modeToggle', hold: 'modeHold', multi: 'modeMulti' } as const

  const { host } = $derived(editor)
  const data = $derived(host.data())
  const shown = $derived(host.shownGroup() ?? '')

  const named = $derived(
    templates(data, data.groups[shown], [t('optionEveryday'), t('optionMeeting'), t('optionNight')]),
  )
  /** 目前輸出與整個插件的選項，做成一顆可以直接切換的按鈕。 */
  const optionList = $derived(
    Object.values(data.options).filter(
      (option) =>
        usableItems(option).length >= MIN_OPTIONS && (option.targets.length === 0 || option.targets.includes(shown)),
    ),
  )

  function add(text: string, template: Template) {
    const area = { x, y, w: DEFAULT_WIDTH, h: 1 }
    const w = isFree(area, Object.values(data.pads), ROWS) ? DEFAULT_WIDTH : 1
    void editor.addPad({ ...area, w, text, ...template })
  }

  /** 沒有場景時，先把目前的狀態存成一個。 */
  async function addScenePad() {
    const scene = data.scenes[0]?.id ?? (await editor.addScene(t('sceneName', { number: 1 })))
    if (scene) add(t('applyScene'), { mode: 'tap', actions: [{ type: 'scene', scene }], options: [] })
  }
</script>

{#snippet tile(label: string, mode: Template['mode'], onclick: () => void, title?: string)}
  <button type="button" {title} {onclick}>{label}<small>{t(MODE_LABELS[mode])}</small></button>
{/snippet}

<p>{t('newPadHint')}</p>
<div class="tiles">
  {#each Object.entries(named) as [name, template] (name)}
    {@render tile(t(LABELS[name as TemplateName]), template.mode, () =>
      add(name === 'blank' ? '' : t(LABELS[name as TemplateName]), template),
    )}
  {/each}
  {@render tile(t('applyScene'), 'tap', addScenePad)}
  {#each optionList as option (option.id)}
    {@render tile(
      host.say(option.shortName ?? option.name),
      'multi',
      () =>
        add(host.say(option.name), optionTemplate(option, (item) => host.say(item.shortName ?? item.name))),
      host.say(option.name),
    )}
  {/each}
</div>

<style>
  p {
    margin: 0 0 10px;
    color: var(--dim);
    font-size: 12px;
  }

  small {
    display: block;
    margin-top: 2px;
    color: var(--dim);
    font-size: 12px;
    line-height: 1.3;
  }
</style>
