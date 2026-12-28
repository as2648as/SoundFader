<script lang="ts">
  import Field from '../components/base/Field.svelte'
  import { t } from '../i18n/index.svelte.ts'
</script>

<Field label="SoundFader" group>{t('version')} {__APP_VERSION__}</Field>
