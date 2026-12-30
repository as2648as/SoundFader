import { Channel, invoke } from '@tauri-apps/api/core'
import {
  ApiError,
  type Changed,
  type Connection,
  type ConnectionHandlers,
  type ErrorCode,
  type MeterTable,
  type Method,
  type Params,
  type Result,
  type ShortcutRun,
} from './api.ts'

type Reply = { id: number; result: unknown } | { id: number; error: { code: ErrorCode; message: string; target?: string } }
type Notification =
  | { method: 'state.changed'; params: Changed }
  | { method: 'meters.table'; params: MeterTable }
  | { method: 'shortcut.run'; params: ShortcutRun }
/** 回覆與通知是 JSON，即時音量是二進位；全部走同一條通道，順序和核心送出的相同。 */
type Incoming = Reply | Notification | ArrayBuffer

interface Waiting {
  resolve: (result: never) => void
  reject: (error: ApiError) => void
}

/** 透過 Tauri 連到本機的核心。 */
export class TauriConnection implements Connection {
  #handlers: ConnectionHandlers | null = null
  #waiting = new Map<number, Waiting>()
  #lastId = 0
  /** 還沒送出的操作。一次只送一批，核心收到的順序才會和操作的順序相同。 */
  #outbox: { id: number; method: Method; params: unknown }[] = []
  #sending = false
  /** 目前佇列裡的都送達後完成。 */
  #sent: Promise<void> = Promise.resolve()
  #connected: Promise<void>

  constructor() {
    const channel = new Channel<Incoming>()
    channel.onmessage = (message) => this.#receive(message)
    this.#connected = invoke('connect', { channel })
  }

  request<M extends Method>(method: M, params: Params<M>): Promise<Result<M>> {
    return new Promise((resolve, reject) => {
      const id = ++this.#lastId
      this.#waiting.set(id, { resolve, reject })
      this.#outbox.push({ id, method, params })
      if (!this.#sending) this.#sent = this.#send()
    })
  }

  flush = (): Promise<void> => this.#sent

  listen(handlers: ConnectionHandlers): () => void {
    this.#handlers = handlers
    return () => (this.#handlers = null)
  }

  async #send() {
    this.#sending = true
    while (this.#outbox.length > 0) {
      const requests = this.#outbox
      this.#outbox = []
      try {
        await this.#connected
        await invoke('send', { requests })
      } catch (error) {
        for (const { id } of requests) this.#take(id)?.reject(new ApiError('failed', String(error)))
      }
    }
    this.#sending = false
  }

  #take(id: number): Waiting | undefined {
    const waiting = this.#waiting.get(id)
    this.#waiting.delete(id)
    return waiting
  }

  #receive(message: Incoming) {
    if (message instanceof ArrayBuffer) {
      this.#handlers?.meters(message)
    } else if ('method' in message) {
      if (message.method === 'state.changed') this.#handlers?.changed(message.params)
      else if (message.method === 'meters.table') this.#handlers?.meterTable(message.params)
      else if (message.method === 'shortcut.run') this.#handlers?.shortcut(message.params)
    } else if ('error' in message) {
      const { code, message: text, target } = message.error
      this.#take(message.id)?.reject(new ApiError(code, text, target))
    } else {
      this.#take(message.id)?.resolve(message.result as never)
    }
  }
}
