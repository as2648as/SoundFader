/** 總覽的群組換位置時的動畫：外框移到新的位置與大小，推桿只平移、不變形。 */
import type { Box, Form } from '../layout-plugins/api.ts'

const MOVE = { duration: 200, easing: 'cubic-bezier(0.2, 0, 0, 1)' }
const APPEAR = 160

interface Inside {
  form: Form
  /** 各支推桿離外框左邊多遠。 */
  channels: Map<string, number>
}

type Spot = Inside & Omit<Box, 'form'>

/** 副本裡只有總輸出，不會在裡面移動，所以不用列。 */
const channelsIn = (card: HTMLElement) => [...card.querySelectorAll<HTMLElement>('[data-channel]')]
const appear = (element: HTMLElement) => element.animate([{ opacity: 0 }, { opacity: 1 }], APPEAR)

export class Glide {
  #running: { animation: Animation; done?: () => void }[] = []
  /** 上一次排好時裡面的樣子；折疊後推桿已經不在畫面上，要先記住。 */
  #last = new Map<string, Inside>()

  /** 目前看到的位置，包含還沒播完的動畫；使用者減少動態時是 null。 */
  before(cards: HTMLElement, elements: Map<string, HTMLElement>): Map<string, Spot> | null {
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return null
    const origin = cards.getBoundingClientRect()
    const spots = new Map<string, Spot>()
    for (const [id, card] of elements) {
      const inside = this.#last.get(id)
      const { left, top, width, height } = card.getBoundingClientRect()
      if (inside) spots.set(id, { ...inside, x: left - origin.left, y: top - origin.top, width, height })
    }
    return spots
  }

  /** 停止還沒播完的動畫，之後才量得到真正的大小。 */
  stop() {
    for (const { animation, done } of this.#running) {
      animation.cancel()
      done?.()
    }
    this.#running = []
  }

  /** 排好之後呼叫；`before` 是 null 時只記住新的位置。`skipped` 正跟著滑鼠移動。 */
  play(before: Map<string, Spot> | null, elements: Map<string, HTMLElement>, boxes: Record<string, Box>, skipped?: string) {
    // 先全部量完再開始播放，才不會反覆重新排版
    const cards = [...elements].map(([id, card]) => {
      const content = card.querySelector<HTMLElement>(':scope > .faders')!
      const group = content.querySelector<HTMLElement>(':scope > .group')!
      const channels = channelsIn(card).map((element) => ({ element, id: element.dataset.channel!, left: element.offsetLeft }))
      const scrolls = group.scrollWidth > group.clientWidth
      return { id, card, box: boxes[id], content, group, scrolls, width: content.offsetWidth, height: content.offsetHeight, channels }
    })
    this.#last = new Map(
      cards.map(({ id, box: { form }, channels }) => [id, { form, channels: new Map(channels.map((one) => [one.id, one.left])) }]),
    )
    if (!before) return
    for (const { id, card, box, content, group, scrolls, width, height, channels } of cards) {
      if (id === skipped) continue
      const was = before.get(id)
      if (!was || was.form !== box.form) {
        this.#run(appear(card))
        continue
      }
      const moved = Math.abs(was.x - box.x) > 0.5 || Math.abs(was.y - box.y) > 0.5
      const resized = Math.abs(was.width - box.width) > 0.5 || Math.abs(was.height - box.height) > 0.5
      if (moved || resized) {
        const size = (from: Spot | Box) => resized && { width: `${from.width}px`, height: `${from.height}px` }
        const frames = [
          { translate: `${was.x - box.x}px ${was.y - box.y}px`, ...size(was) },
          { translate: '0px 0px', ...size(box) },
        ] as Keyframe[]
        if (resized) {
          card.setAttribute('data-gliding', '')
          Object.assign(content.style, { flex: 'none', width: `${width}px`, height: `${height}px` })
        }
        this.#run(card.animate(frames, MOVE), () => {
          card.removeAttribute('data-gliding')
          Object.assign(content.style, { flex: '', width: '', height: '' })
        })
      }
      for (const { element, id: channel, left } of channels) {
        const from = was.channels.get(channel)
        if (from === undefined) this.#run(appear(element))
        else if (box.form === 'strips' && Math.abs(from - left) > 0.5) {
          // 平移中的推桿會暫時超出範圍；本來就放得下時不能捲動，才不會冒出捲軸把推桿壓矮
          if (!scrolls) group.style.overflowX = 'clip'
          this.#run(element.animate([{ translate: `${from - left}px 0px` }, { translate: '0px 0px' }], MOVE), () => {
            group.style.overflowX = ''
          })
        }
      }
    }
  }

  #run(animation: Animation, done?: () => void) {
    this.#running.push({ animation, done })
    if (done) animation.onfinish = done
  }
}
