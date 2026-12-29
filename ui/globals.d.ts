/** 建置時代入 package.json 的版本。 */
declare const __APP_VERSION__: string

/** 建置後的內建排法與樣式，只有預覽與測試使用，見 scripts/basic-modules.ts。 */
declare module 'virtual:basic-layouts' {
  const layouts: import('./layout-plugins/api.ts').Layout[]
  export default layouts
}

declare module 'virtual:basic-styles' {
  const styles: import('./style-plugins/api.ts').ReadyStyle[]
  export default styles
}
