<script lang="ts">
  import type { FaderStyleProps } from '../../../ui/style-plugins/api.ts'
  import Bar from './Bar.svelte'

  let props: FaderStyleProps = $props()
</script>

<Bar {...props} kind="inside" />
