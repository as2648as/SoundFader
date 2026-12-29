<!-- 插件的元件拋出錯誤時通知主程式，不影響其他部分 -->
<script lang="ts">
  import type { Component } from 'svelte'

  interface Own {
    component: Component<any>
    props: Record<string, unknown>
    onerror: (error: unknown) => void
  }

  let { component: Plugin, props, onerror }: Own = $props()

  let instance = $state.raw<Record<string, any>>()
  /** 元件用 `export function` 匯出的內容。 */
  export const exported = () => instance
</script>

<svelte:boundary {onerror}>
  <Plugin {...props} bind:this={instance} />
</svelte:boundary>
