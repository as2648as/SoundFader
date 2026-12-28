import { t } from '../i18n/index.svelte.ts'
import type { Plugin } from '../state/api.ts'

/** 插件提供哪些能力，例如「裝置、排法」；讀不出來時是空的。 */
export const abilitiesOf = ({ provides }: Plugin): string =>
  provides.map((ability) => t(`ability.${ability}`)).join(t('listSeparator'))
