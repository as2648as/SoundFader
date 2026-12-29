<!-- 單獨指定這一支推桿的樣式；選項仍然是那種樣式共用的 -->
<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import type { Fader } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import Section from './Section.svelte'

  let { editor, fader }: { editor: Editor; fader: Fader } = $props()

  const label = $derived(t(fader.master ? 'masterStyle' : 'faderStyle'))
  const choices = $derived(editor.host.styleChoices(fader.style))
</script>

<Section title={label}>
  <select
    aria-label={label}
    value={fader.style ?? ''}
    onchange={(event) => void editor.updateFader(fader.id, { style: event.currentTarget.value || null })}
  >
    {#each choices as { value, label, note } (value)}<option {value}>{note ? `${label} (${note})` : label}</option>{/each}
  </select>
</Section>
