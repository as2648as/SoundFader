/** README 圖片裡的文字，兩種語言各一份。 */
import type { Words } from './stage.ts'

export const LANGUAGES: Words[] = [
  {
    locale: 'en-US',
    folder: '',
    apps: { w1: 'Browser', w2: 'Music', w3: 'Game', w4: 'Meeting', w5: 'Voice chat', w8: 'Movies' },
    outputs: { ws: 'Speakers', ws2: 'Headphones', ws3: 'TV', dac: 'Studio speakers', win: 'Monitor', vmic: 'Virtual mic', phone: 'Phone' },
    sources: { mic: 'Mic', sys: 'System', chat: 'Chat', web: 'Browser' },
    pads: { meeting: 'Meeting', night: 'Night', mute: 'Mute all', listen: 'Listening mode', movie: 'Movie night' },
    modes: ['Everyday', 'Meeting', 'Night'],
    captions: {
      level: 'A fader for every app',
      move: 'Drag an app to another output',
      layout: 'See every output at once',
      look: 'Make it look the way you like',
      press: 'Change several things with one button',
    },
    tray: {
      open: 'Click the tray icon to open the panel',
      level: 'Adjust each app right here',
      close: 'Click anywhere else to close it',
      wheel: 'Or just scroll over the icon',
      time: '10:30 AM',
      date: '12/28/2026',
    },
    tagline: ['A fader for every sound on your PC', 'Built-in plugins for Windows audio, including spatial sound, and VB-Audio Matrix'],
    buttons: { edit: 'Edit layout', settings: 'Settings' },
  },
  {
    locale: 'zh-TW',
    folder: 'zh-TW',
    apps: { w1: '瀏覽器', w2: '音樂', w3: '遊戲', w4: '會議', w5: '語音聊天', w8: '電影' },
    outputs: { ws: '喇叭', ws2: '耳機', ws3: '電視', dac: '監聽喇叭', win: '螢幕', vmic: '虛擬麥克風', phone: '手機' },
    sources: { mic: '麥克風', sys: '系統', chat: '聊天', web: '瀏覽器' },
    pads: { meeting: '開會', night: '夜間', mute: '全部靜音', listen: '聆聽模式', movie: '看電影' },
    modes: ['日常', '會議', '夜間'],
    captions: {
      level: '每個程式都有自己的推桿',
      move: '拖一下，就換到別的輸出',
      layout: '一次看到所有輸出',
      look: '換成你喜歡的樣子',
      press: '一個按鈕，同時改好幾項',
    },
    tray: {
      open: '點系統匣圖示，打開小面板',
      level: '每個程式都能在這裡調',
      close: '點其他地方就收起',
      wheel: '在圖示上滾動，也能調音量',
      time: '上午 10:30',
      date: '2026/12/28',
    },
    tagline: ['電腦上的每個聲音，都有自己的推桿', '內建 Windows 音效 (包含虛擬音效) 與 VB-Audio Matrix 插件'],
    buttons: { edit: '編輯版面', settings: '設定' },
  },
]
