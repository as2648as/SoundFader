<script lang="ts">
  import { onDestroy } from 'svelte'
  import { t } from '../../i18n/index.svelte.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import TextInput from '../base/TextInput.svelte'

  interface Props {
    editor: Editor
    label: string
    scene: string
    onchange: (scene: string) => void
  }

  let { editor, label, scene, onchange }: Props = $props()

  const SAVED_MS = 1600

  const scenes = $derived(editor.host.data().scenes)
  const current = $derived(scenes.find(({ id }) => id === scene))

  /** 更新後短暫顯示已完成，否則看不出有沒有存下來。 */
  let saved = $state(false)
  let timer: ReturnType<typeof setTimeout> | undefined
  onDestroy(() => clearTimeout(timer))

  async function add() {
    const id = await editor.addScene(t('sceneName', { number: scenes.length + 1 }))
    if (id) onchange(id)
  }

  async function capture() {
    if (!(await editor.updateScene(scene, { capture: true }))) return
    saved = true
    clearTimeout(timer)
    timer = setTimeout(() => (saved = false), SAVED_MS)
  }
</script>

<select
  class={{ broken: !current }}
  aria-label={label}
  value={scene}
  onchange={(event) => onchange(event.currentTarget.value)}
>
  {#if !current}<option value={scene}>{t('target.missing')}</option>{/if}
  {#each scenes as { id, name } (id)}<option value={id}>{name.trim() || t('name.untitled')}</option>{/each}
</select>
{#if current}
  <TextInput
    label={t('sceneNameLabel')}
    value={current.name}
    placeholder={t('name.untitled')}
    oninput={(name) => void editor.updateScene(scene, { name })}
  />
  <button type="button" onclick={capture}>{saved ? t('sceneSaved') : t('updateScene')}</button>
  <button type="button" onclick={() => void editor.removeScene(scene)}>{t('removeScene')}</button>
{/if}
<button type="button" onclick={add}>{t('saveScene')}</button>
<small>{t('sceneHint')}</small>

<style>
  select {
    width: 100%;
  }

  .broken {
    border-color: #ffb454;
  }

  small {
    color: var(--dim);
    font-size: 12px;
    line-height: 18px;
  }
</style>
