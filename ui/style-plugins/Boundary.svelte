<!-- 元件拋出錯誤時通知主程式，不影響其他推桿 -->
<script lang="ts">
  import type { FaderStyle, FaderStyleProps } from './api.ts'

  interface Props {
    component: FaderStyle['component']
    props: FaderStyleProps
    onerror: (error: unknown) => void
  }

  let { component: Style, props, onerror }: Props = $props()
</script>

<svelte:boundary {onerror}>
  <Style channel={props.channel} controls={props.controls} meter={props.meter} options={props.options} />
</svelte:boundary>
