<script lang="ts">
  import { SETTING_ICONS, type SettingIcon } from './icons.ts'

  let { name }: { name: SettingIcon } = $props()
</script>

<svg viewBox="0 0 24 24" aria-hidden="true"><path d={SETTING_ICONS[name]} /></svg>

<style>
  svg {
    width: 100%;
    height: 100%;
  }
</style>
