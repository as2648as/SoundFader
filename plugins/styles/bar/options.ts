/** 直條的選項。鍵與值存在使用者的設定，發布後不可更改。 */
import type { Option } from '../../../ui/style-plugins/api.ts'
import { EFFECTS } from '../../../ui/style-plugins/kit/effects.ts'
import { TITLE } from '../../../ui/style-plugins/kit/title.ts'

/** `inside` 音量表在推桿裡，`beside` 音量表在旁邊，`meter` 音量表佔滿操作區。 */
export type Kind = 'inside' | 'beside' | 'meter'

const CAP: Option = {
  id: 'cap',
  name: { en: 'Fader cap', 'zh-TW': '推桿帽', 'zh-CN': '推子帽', ja: 'つまみの形' },
  type: 'choice',
  default: 'glass',
  items: [
    { id: 'glass', name: { en: 'Glass', 'zh-TW': '薄玻璃片', 'zh-CN': '薄玻璃片', ja: '薄いガラス' } },
    { id: 'line', name: { en: 'Line', 'zh-TW': '細光線', 'zh-CN': '细光线', ja: '細いライン' } },
    { id: 'arrows', name: { en: 'Arrows', 'zh-TW': '兩側箭頭', 'zh-CN': '两侧箭头', ja: '両側の矢印' } },
  ],
}

const CHANNELS: Option = {
  id: 'channels',
  name: { en: 'Meter channels', 'zh-TW': '音量表聲道', 'zh-CN': '电平表声道', ja: 'メーターのチャンネル' },
  type: 'choice',
  default: 'merged',
  items: [
    { id: 'merged', name: { en: 'Combined', 'zh-TW': '合併', 'zh-CN': '合并', ja: 'まとめる' } },
    { id: 'split', name: { en: 'Separate', 'zh-TW': '各聲道分開', 'zh-CN': '各声道分开', ja: 'チャンネル別' } },
  ],
}

const TICKS: Option = {
  id: 'ticks',
  name: { en: 'Show scale (every 6 dB)', 'zh-TW': '顯示刻度 (每 6 dB)', 'zh-CN': '显示刻度 (每 6 dB)', ja: '目盛りを表示 (6 dB ごと)' },
  type: 'switch',
  default: true,
}

export const BAR_OPTIONS = [TITLE, CHANNELS, CAP, TICKS, EFFECTS]
/** 音量表為主時，推桿帽固定是細長的一塊。 */
export const METER_OPTIONS = [TITLE, CHANNELS, TICKS, EFFECTS]
