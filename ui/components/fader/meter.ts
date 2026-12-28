/** 樣式插件使用的音量表：把插件的程式接到主程式的更新，出錯時停止並通知。 */
import type { MeterBoard, MeterTarget } from '../../state/meters.ts'
import type { Meter } from '../../style-plugins/api.ts'

interface Host {
  board: MeterBoard
  id: string
  isHorizontal: () => boolean
  onerror: (error: unknown) => void
}

export function createMeter({ board, id, isHorizontal, onerror }: Host): Meter {
  /** 插件的程式在更新音量時執行，拋出錯誤會讓其他推桿也停住。 */
  const guard = (run: () => void) => {
    try {
      run()
    } catch (error) {
      onerror(error)
    }
  }
  const made = new Map<string, Meter>()

  function create(target: MeterTarget): Meter {
    return {
      cover: (element) => board.cover(target, isHorizontal, element),
      peak: (element) => board.peak(target, isHorizontal, element),
      watch: (change) => (element) => board.watch(target, (level) => guard(() => change(level, element))),
      animate: (change) => (element) => {
        const reduced = matchMedia('(prefers-reduced-motion: reduce)')
        let stop: (() => void) | null = null
        const end = () => {
          if (!stop) return
          stop()
          stop = null
          guard(() => change(null, element))
        }
        const follow = () => {
          if (reduced.matches) end()
          else stop ??= board.animate((time) => guard(() => change(time, element)))
        }
        follow()
        reduced.addEventListener('change', follow)
        return () => {
          reduced.removeEventListener('change', follow)
          end()
        }
      },
      // 同一個部分每次都給相同的物件，元件更新時才不會重新登記
      of({ lane, scale = 'fader' }) {
        const key = `${lane} ${scale}`
        let meter = made.get(key)
        if (!meter) made.set(key, (meter = create({ id, channel: lane, scale })))
        return meter
      },
    }
  }
  return create({ id, scale: 'fader' })
}
