<!-- 編輯版面時拖曳換順序的把手 -->
<script lang="ts">
  import type { GripPart } from '../../../layout-plugins/view.ts'
  import Grip from '../../edit/Grip.svelte'
  import type { PartProps } from '../parts.svelte.ts'
  import { channelIn } from '../state.ts'

  let { ui, part }: PartProps<GripPart> = $props()

  const channel = $derived(channelIn(ui.panel, part.id))
  const { edit } = $derived(ui.channels)
</script>

{#if channel && edit}<Grip {channel} {edit} horizontal={part.direction === 'horizontal'} />{/if}
