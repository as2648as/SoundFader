<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window'
  import TitleBar from './components/TitleBar.svelte'

  const appWindow = getCurrentWindow()
  let maximized = $state(false)

  async function updateMaximized() {
    maximized = await appWindow.isMaximized()
  }

  updateMaximized()
</script>

<svelte:window onresize={updateMaximized} />

<TitleBar
  {maximized}
  onminimize={() => appWindow.minimize()}
  ontogglemaximize={() => appWindow.toggleMaximize()}
  onclose={() => appWindow.close()}
/>
<main></main>
