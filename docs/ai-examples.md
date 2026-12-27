# 變更清單範例

- 目的：查開會模式、按住說話與壓低音樂的完整 `ops`。
- 內容索引：
  - 「開會模式」：新增路由，並用一顆按鈕切換多支推桿。
  - 「按住說話」：平常靜音，按住才有聲音。
  - 「壓低音樂」：按住時降低音量。

`<…>` 換成 `get_state` 取得的識別碼。自動測試會實際套用每一份範例。

## 開會模式

按一次靜音瀏覽器和遊戲，並把麥克風送到虛擬麥克風；再按一次全部恢復。

```json
[
  {
    "method": "fader.add",
    "params": { "group": "<虛擬麥克風>", "routes": [{ "source": "<麥克風的來源>" }] },
    "as": "mic"
  },
  {
    "method": "pad.add",
    "params": {
      "text": "開會模式",
      "mode": "toggle",
      "actions": [
        { "type": "mute", "target": { "type": "faders", "ids": ["<瀏覽器的推桿>", "<遊戲的推桿>"] }, "value": "on" },
        { "type": "volume", "target": { "type": "faders", "ids": ["$mic"] }, "db": 0 },
        { "type": "mute", "target": { "type": "faders", "ids": ["$mic"] }, "value": "off" }
      ]
    }
  }
]
```

- 虛擬麥克風裡已經有麥克風的推桿時，拿掉第一項，把 `$mic` 換成那支推桿。
- 新的路由先保持靜音。使用者在 SoundFader 按這顆按鈕或解除靜音後，才會有聲音。

## 按住說話

麥克風平常靜音，按住按鈕時才有聲音。

```json
[
  { "method": "fader.mute", "params": { "id": "<麥克風的推桿>", "mute": true } },
  {
    "method": "pad.add",
    "params": {
      "text": "按住說話",
      "mode": "hold",
      "actions": [
        { "type": "mute", "target": { "type": "faders", "ids": ["<麥克風的推桿>"] }, "value": "off" }
      ]
    }
  }
]
```

## 壓低音樂

按住時音樂降低 12 dB，放開恢復。

```json
[
  {
    "method": "pad.add",
    "params": {
      "text": "壓低音樂",
      "mode": "hold",
      "actions": [
        { "type": "adjust", "target": { "type": "faders", "ids": ["<音樂的推桿>"] }, "by": -12 }
      ]
    }
  }
]
```
