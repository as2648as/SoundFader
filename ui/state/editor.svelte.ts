import {
  ApiError,
  type Connection,
  type ErrorCode,
  type Fader,
  type FaderChange,
  type Group,
  type Route,
  type Say,
  type Snapshot,
} from './api.ts'
import type { Icons } from './icons.svelte.ts'

/** 側欄正在編輯什麼。 */
export type Selection =
  /** 推桿或總推桿；沒有總推桿的群組也用它的識別碼。 */
  | { kind: 'channel'; id: string }
  | { kind: 'newFader' }
  | { kind: 'deleted'; id: string; name: string; undo: string }

/** 編輯需要從面板取得的東西。 */
export interface EditorHost {
  data: () => Snapshot
  request: Connection['request']
  say: (say: Say) => string
  icons: Icons
  channelName: (fader: Fader) => string
  groupName: (group: Group) => string
  /** 單一輸出目前顯示的群組；沒有任何群組時是 null。 */
  shownGroup: () => string | null
  showGroup: (id: string) => void
  /** 看得到的推桿或需要的來源電平改變了。 */
  refreshMeters: () => void
}

/** 編輯版面的狀態：是否在編輯、側欄選了什麼，以及送出修改。關掉就可以忘記，不必存檔。 */
export class Editor {
  readonly host: EditorHost
  #active = $state(false)
  #selection = $state.raw<Selection | null>(null)
  /** 上一次修改失敗的原因；選別的東西或下一次修改成功後清掉。 */
  failure = $state<ErrorCode | null>(null)
  /** 側欄正在顯示這些來源的電平。 */
  #sources = $state.raw<readonly string[]>([])

  constructor(host: EditorHost) {
    this.host = host
  }

  get active() {
    return this.#active
  }

  get sources() {
    return this.#sources
  }

  /** 選取的項目被別處移除時，側欄跟著關閉。 */
  selection: Selection | null = $derived.by(() => {
    const selected = this.#selection
    if (selected?.kind !== 'channel') return selected
    const { faders, groups } = this.host.data()
    return selected.id in faders || selected.id in groups ? selected : null
  })

  enter() {
    if (this.#active) return
    this.#active = true
    this.host.refreshMeters()
  }

  leave() {
    if (!this.#active) return
    this.select(null)
    this.#active = false
    this.host.refreshMeters()
  }

  select(selection: Selection | null) {
    this.#selection = selection
    this.failure = null
  }

  /** 再點一次已經選取的推桿會關閉側欄。 */
  toggleChannel(id: string) {
    const { selection } = this
    if (selection?.kind === 'channel' && selection.id === id) this.select(null)
    // 隱藏後群組的順序會改變，要停在目前的群組
    else this.openChannel(id)
  }

  /** 進入編輯，切到所在的群組並選取。 */
  openChannel(id: string) {
    this.enter()
    this.host.showGroup(this.host.data().faders[id]?.group ?? id)
    this.select({ kind: 'channel', id })
  }

  /** 切換群組後，看不到的推桿不再選取。 */
  groupShown(id: string) {
    const { selection } = this
    if (selection?.kind !== 'channel') return
    if ((this.host.data().faders[selection.id]?.group ?? selection.id) !== id) this.select(null)
  }

  watchSources(sources: readonly string[]) {
    this.#sources = sources
    this.host.refreshMeters()
  }

  /** 送出修改；失敗時在側欄說明，回傳 null。 */
  async run<T>(work: Promise<T>): Promise<T | null> {
    try {
      const result = await work
      this.failure = null
      return result
    } catch (error) {
      this.failure = error instanceof ApiError ? error.code : 'failed'
      console.warn('修改沒有完成', error)
      return null
    }
  }

  // ---- 推桿與群組 ----

  updateFader(id: string, change: FaderChange) {
    return this.run(this.host.request('fader.update', { id, ...change }))
  }

  updateGroup(id: string, change: { name?: string | null; hidden?: boolean }) {
    return this.run(this.host.request('group.update', { id, ...change }))
  }

  setHidden(id: string, hidden: boolean) {
    return id in this.host.data().groups ? this.updateGroup(id, { hidden }) : this.updateFader(id, { hidden })
  }

  async addFader(group: string, routes: Route[], name: string) {
    const added = await this.run(
      this.host.request('fader.add', { group, routes, ...(name.trim() && { name: name.trim() }) }),
    )
    if (added) this.openChannel(added.id)
  }

  async removeFader(id: string) {
    const { data, channelName, request } = this.host
    const name = channelName(data().faders[id])
    const removed = await this.run(request('fader.remove', { id }))
    if (removed) this.select({ kind: 'deleted', id, name, undo: removed.undo })
  }

  /** 復原剛才的刪除，並重新選取它。 */
  async undo({ id, undo }: Extract<Selection, { kind: 'deleted' }>) {
    if (await this.run(this.host.request('changes.undo', { undo }))) this.openChannel(id)
  }
}
