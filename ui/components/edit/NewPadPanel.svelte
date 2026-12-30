<script lang="ts">
  import { t } from '../../i18n/index.svelte.ts'
  import { isFree, MAX_ROWS } from '../../layout/pads.ts'
  import type { Fn } from '../../state/api.ts'
  import type { Editor } from '../../state/editor.svelte.ts'
  import FunctionUses from './FunctionUses.svelte'
  import Section from './Section.svelte'

  let { editor, x, y }: { editor: Editor; x: number; y: number } = $props()

  const DEFAULT_WIDTH = 2

  function add(fn: Fn, text: string) {
    const area = { x, y, w: DEFAULT_WIDTH, h: 1 }
    const w = isFree(area, Object.values(editor.host.data().pads), MAX_ROWS) ? DEFAULT_WIDTH : 1
    void editor.addPad({ ...area, w, text, function: fn })
  }
</script>

<Section title={t('askPressed')}>
  <FunctionUses {editor} onuse={add} />
</Section>
