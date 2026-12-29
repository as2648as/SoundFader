<!-- 旋鈕：轉到哪裡是音量，外圈是目前的聲音 -->
<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'
  import Row from './Row.svelte'
  import Strip from './Strip.svelte'

  let props: FaderStyleProps = $props()

  const Shape = $derived(props.channel.horizontal ? Row : Strip)
</script>

<Shape {...props} />
