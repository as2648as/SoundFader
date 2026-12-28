<!-- 三種直條共用的外觀，只有音量表與推桿的關係不同 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'
  import type { Kind } from './options.ts'
  import Row from './Row.svelte'
  import Strip from './Strip.svelte'

  let props: FaderStyleProps & { kind: Kind } = $props()

  const Shape = $derived(props.channel.horizontal ? Row : Strip)
</script>

<Shape {...props} />
