/** 介面預覽：用假資料操作，不需要開啟 SoundFader。網址加上 ?bare 只顯示介面，給測試用。 */
import { mount } from 'svelte'
import '../../styles/base.css'
import Preview from './Preview.svelte'

mount(Preview, { target: document.getElementById('app')! })
