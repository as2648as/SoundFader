import { masterOf } from './master.ts'
import type { Change, Json } from '../layout-plugins/api.ts'
import { moveItem, rearrange } from '../layout/order.ts'
import {
  ApiError,
  type Connection,
  type ErrorCode,
  type Fader,
  type FaderChange,
  type Group,
  type LookChange,
  type Pad,
  type PadChange,
  type Params,
  type Say,
  type Snapshot,
} from './api.ts'
import type { Icons } from './icons.svelte.ts'
import type { PadTexts } from './pad-texts.ts'
import type { ScreenName } from './screens.ts'
import type { StyleField, TitleStyle } from './view.ts'

/** 側欄正在編輯什麼。 */
export type Selection =
  /** 推桿或總推桿；沒有總推桿的群組也用它的識別碼。 */
  | { kind: 'channel'; id: string }
  | { kind: 'newFader' }
  | { kind: 'pad'; id: string }
  /** 在這一格新增按鈕。 */
  | { kind: 'newPad'; x: number; y: number }
  | { kind: 'deleted'; what: 'fader' | 'pad'; id: string; name: string; undo: string }

/** 總覽還沒存檔的調整。 */
export interface Arrangement {
  /** 哪一種排法。 */
  layout: string
  order: string[] | undefined
  data: Record<string, Json>
  /** 沒有改變時是 undefined；null 是清掉。 */
  shared: Json | undefined
  folded: Record<string, boolean> | undefined
}

/** 編輯需要從面板取得的東西。 */
export interface EditorHost {
  data: () => Snapshot
  request: Connection['request']
  say: (say: Say) => string
  icons: Icons
  padTexts: PadTexts
  channelName: (fader: Fader) => string
  /** 編輯樣式需要的內容；`own` 是目前單獨指定的。 */
  styleField: (own: string | null) => StyleField
  /** 標題實際的樣子。 */
  titleStyle: (fader: Fader) => TitleStyle
  groupName: (group: Group) => string
  /** 單一輸出目前顯示的群組；沒有任何群組時是 null。 */
  shownGroup: () => string | null
  showGroup: (id: string) => void
  /** 推桿在折疊的群組裡時先展開。 */
  unfoldFor: (id: string) => void
  /** 切換到看得見改變的畫面；`before` 是改變前的狀態。 */
  revealChange: (before: Snapshot) => void
  /** 改這個畫面自己的那一份時，和操作一起送出；沒有寫的就是主畫面。 */
  onScreen: { screen?: ScreenName }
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
  /** 上一次逐步復原沒有做到的原因；使用者關掉說明後是 null。 */
  undoProblem = $state<'conflict' | 'failed' | 'nothing' | null>(null)
  /** 按鈕設定開著哪一頁；換另一顆按鈕時維持同一頁。 */
  padTab = $state<'function' | 'look'>('function')
  /** 拖曳中，或已經放開、核心還沒確認的推桿順序。 */
  #order = $state.raw<{ group: string; ids: string[] } | null>(null)
  /** 拖曳中，或核心還沒確認的輸出順序；只列出同一段的輸出。 */
  #outputs = $state.raw<string[] | null>(null)
  #arrangement = $state.raw<Arrangement | null>(null)
  /** 已經送出、還沒確認的那一次。 */
  #sending: Arrangement | null = null
  /** 已經送出、核心還沒確認的修改有幾個。 */
  #unconfirmed = $state(0)
  /** 打開了「只改這一支」的推桿。 */
  #separate = $state<string | null>(null)
  /** 側欄正在顯示這些來源的電平。 */
  #sources = $state.raw<readonly string[]>([])

  constructor(host: EditorHost) {
    this.host = host
  }

  get active() {
    return this.#active
  }

  get order() {
    return this.#order
  }

  get outputs() {
    return this.#outputs
  }

  /** 總覽拖曳中，或已經放開、核心還沒確認的調整。 */
  get arrangement() {
    return this.#arrangement
  }

  get sources() {
    return this.#sources
  }

  /** 選取的項目被別處移除時，側欄跟著關閉。 */
  selection: Selection | null = $derived.by(() => {
    const selected = this.#selection
    const { faders, groups, pads } = this.host.data()
    if (selected?.kind === 'channel') return selected.id in faders || selected.id in groups ? selected : null
    if (selected?.kind === 'pad') return selected.id in pads ? selected : null
    return selected
  })

  enter() {
    if (this.#active) return
    this.#active = true
    this.#tell('edit.begin')
    this.host.refreshMeters()
  }

  leave() {
    if (!this.#active) return
    this.select(null)
    this.#active = false
    this.undoProblem = null
    this.#tell('edit.end')
    this.host.refreshMeters()
  }

  #tell(method: 'edit.begin' | 'edit.end' | 'edit.step') {
    this.host.request(method, {}).catch((error) => console.warn('操作沒有完成', error))
  }

  // ---- 逐步復原 ----

  /** 剛做的修改馬上就能復原：核心依送出的順序執行，輪到復原時已經記成一步。 */
  get canUndo() {
    return this.#active && (this.host.data().undoSteps > 0 || this.#unconfirmed > 0)
  }

  /** 送出可以復原的修改時呼叫。核心先更新步數才回覆，所以中間不會變成不能復原。 */
  follow(work: Promise<unknown>) {
    this.#unconfirmed++
    const done = () => void this.#unconfirmed--
    work.then(done, done)
  }

  /** 使用者開始另一個動作；一次拖曳或一段輸入期間送出的修改，合併成同一步。 */
  startStep() {
    if (this.#active) this.#tell('edit.step')
  }

  /** 退回上一步；離開編輯後紀錄仍保留到程式關閉，再進編輯就能繼續退回。 */
  async undoStep() {
    if (!this.canUndo) return
    const before = this.host.data()
    this.undoProblem = null
    try {
      const { status } = await this.host.request('edit.undo', {})
      if (!this.#active) return
      // 原本就沒有步驟時，是剛才的修改沒有實際改變，不必說明
      if (status === 'nothing' && before.undoSteps > 0) this.undoProblem = 'nothing'
    } catch (error) {
      console.warn('復原沒有完成', error)
      if (this.#active) this.undoProblem = error instanceof ApiError && error.code === 'conflict' ? 'conflict' : 'failed'
      return
    }
    this.failure = null
    this.host.revealChange(before)
    if (this.#isRestored()) this.select(null)
  }

  /** 側欄是「已刪除」或「在這一格新增」，但項目已經回來了。 */
  #isRestored() {
    const { selection } = this
    const { faders, pads } = this.host.data()
    if (selection?.kind === 'deleted') return selection.id in (selection.what === 'pad' ? pads : faders)
    if (selection?.kind !== 'newPad') return false
    const { x, y } = selection
    return Object.values(pads).some((pad) => x >= pad.x && x < pad.x + pad.w && y >= pad.y && y < pad.y + pad.h)
  }

  select(selection: Selection | null) {
    this.#selection = selection
    this.failure = null
  }

  /** 再點一次已經選取的推桿會關閉側欄。 */
  toggleChannel(id: string) {
    const { selection } = this
    const { faders } = this.host.data()
    const isSame = (other: string) => other === id || (faders[other]?.master && faders[other].group === id)
    if (selection?.kind === 'channel' && isSame(selection.id)) this.select(null)
    // 隱藏後群組的順序會改變，要停在目前的群組
    else this.openChannel(id)
  }

  /** 進入編輯，切到所在的群組並選取。 */
  openChannel(id: string) {
    this.enter()
    const { groups, faders } = this.host.data()
    const group = groups[id]
    const channel = (group && masterOf(faders, group)?.id) ?? id
    this.host.showGroup(faders[channel]?.group ?? id)
    this.host.unfoldFor(channel)
    this.select({ kind: 'channel', id: channel })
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

  /** 同一個來源的外觀一起改，除非這一支有自己的。 */
  updateLook(fader: Fader, change: LookChange) {
    return fader.source === null || this.isSeparate(fader)
      ? this.updateFader(fader.id, change)
      : this.run(this.host.request('source.update', { id: fader.source, ...change }))
  }

  /** 正在只改這一支的外觀。剛打開時還沒有存下任何不同，所以另外記著。 */
  isSeparate = (fader: Fader) => fader.ownLook || this.#separate === fader.id

  /** 來源在別的輸出也有推桿，或這一支已經有自己的外觀，才需要選。 */
  canSeparate(fader: Fader) {
    const others = Object.values(this.host.data().faders)
    return fader.ownLook || (fader.source !== null && others.some(({ id, source, listed }) => listed && id !== fader.id && source === fader.source))
  }

  /** 關掉時清除它自己的外觀，回到跟著來源。 */
  setSeparate(fader: Fader, separate: boolean) {
    this.#separate = separate ? fader.id : null
    if (!separate && fader.ownLook) void this.updateFader(fader.id, { name: null, color: null, icon: null, title: null, style: null })
  }

  updateGroup(id: string, change: { name?: string | null }) {
    return this.run(this.host.request('group.update', { id, ...change }))
  }

  /** 只在這個畫面隱藏。 */
  setHidden(id: string, hidden: boolean) {
    const method = id in this.host.data().groups ? 'group.update' : 'fader.update'
    return this.run(this.host.request(method, { id, hidden, ...this.host.onScreen }))
  }

  async addFader(group: string, source: string, name: string) {
    const added = await this.run(
      this.host.request('fader.add', { group, source, ...(name.trim() && { name: name.trim() }) }),
    )
    if (added) this.openChannel(added.id)
  }

  async removeFader(id: string) {
    const { data, channelName, request } = this.host
    const name = channelName(data().faders[id])
    const removed = await this.run(request('fader.remove', { id }))
    if (removed) this.select({ kind: 'deleted', what: 'fader', id, name, undo: removed.undo })
  }

  // ---- 推桿的順序 ----

  /** 核心目前的順序；隱藏的推桿固定排在最後，不能移動。 */
  #saved(group: string) {
    const { groups, faders } = this.host.data()
    return groups[group].faders.filter((id) => faders[id].listed && !faders[id].hidden)
  }

  /** 畫面上的順序。 */
  #shown(group: string) {
    const { faders } = this.host.data()
    const ids = this.#order?.group === group ? this.#order.ids : this.#saved(group)
    return ids.filter((id) => id in faders).map((id) => ({ id, lockedSlot: faders[id].slot }))
  }

  /** 移到另一支推桿前面，null 是最後；先只改畫面，放開後才送出。 */
  moveFader(id: string, beforeId: string | null) {
    const { group } = this.host.data().faders[id]
    this.#order = { group, ids: moveItem(this.#shown(group), id, beforeId).map((item) => item.id) }
  }

  async commitOrder() {
    const order = this.#order
    if (!order) return
    // 拖回原位時畫面沒有改變，不能算一步
    if (order.ids.join() !== this.#saved(order.group).join()) await this.run(this.host.request('fader.order', order))
    if (this.#order === order) this.#order = null
  }

  cancelOrder() {
    this.#order = null
  }

  /** 往前或往後移一格，跳過鎖定的推桿。 */
  nudgeFader(id: string, step: -1 | 1) {
    const free = this.#shown(this.host.data().faders[id].group).filter(({ lockedSlot }) => lockedSlot === null)
    const index = free.findIndex((item) => item.id === id)
    if (index < 0 || !free[index + step]) return
    this.moveFader(id, free[step < 0 ? index - 1 : index + 2]?.id ?? null)
    return this.commitOrder()
  }

  // ---- 輸出的順序 ----

  /** 移到同一段的另一個輸出前面，null 是最後；先只改畫面，放開後才送出。 */
  moveOutput(id: string, beforeId: string | null, peers: readonly string[]) {
    this.#outputs = moveItem(this.#movable(peers), id, beforeId).map((item) => item.id)
  }

  /** 隱藏的輸出固定排在最後，不能移動。 */
  #movable(peers: readonly string[]) {
    const { groupOrder, groups } = this.host.data()
    const order = this.#outputs ? rearrange(groupOrder, this.#outputs) : groupOrder
    return order.filter((id) => peers.includes(id) && !groups[id].hidden).map((id) => ({ id, lockedSlot: null }))
  }

  async commitOutputs() {
    const ids = this.#outputs
    if (!ids) return
    await this.run(this.host.request('group.order', { ids }))
    if (this.#outputs === ids) this.#outputs = null
  }

  cancelOutputs() {
    this.#outputs = null
  }

  nudgeOutput(id: string, step: -1 | 1, peers: readonly string[]) {
    const items = this.#movable(peers)
    const index = items.findIndex((item) => item.id === id)
    if (index < 0 || !items[index + step]) return
    this.moveOutput(id, items[step < 0 ? index - 1 : index + 2]?.id ?? null, peers)
    return this.commitOutputs()
  }

  // ---- 總覽的排列 ----

  /**
   * 先只改畫面，放開後才送出。
   * `base` 是動作開始時還沒確認的調整；拖曳的每一步都從它算起，不累加。沒有改變時回到 `base`。
   */
  arrange(layout: string, { order, data = {}, shared, folded }: Change, base: Arrangement | null) {
    if (!order && !folded && shared === undefined && Object.keys(data).length === 0) {
      this.#arrangement = base
      return
    }
    const kept = base?.layout === layout ? base : null
    this.#arrangement = {
      layout,
      order: order ?? kept?.order,
      data: { ...kept?.data, ...data },
      shared: shared === undefined ? kept?.shared : shared,
      folded: folded || kept?.folded ? { ...kept?.folded, ...folded } : undefined,
    }
  }

  /** 一次動作只送一次，順序與內容才會一起存檔、一起復原。 */
  async commitArrangement() {
    const arrangement = this.#arrangement
    // 沒有改變時留下的是上一次的，已經送出了
    if (!arrangement || arrangement === this.#sending) return
    this.#sending = arrangement
    await this.run(this.host.request('group.arrange', { ...arrangement, ...this.host.onScreen }))
    if (this.#sending === arrangement) this.#sending = null
    if (this.#arrangement === arrangement) this.#arrangement = null
  }

  /** 回到動作開始前；上一次的調整可能還在等核心確認。 */
  cancelArrangement() {
    this.#arrangement = this.#sending
  }

  /** 復原剛才的刪除，並重新選取它。 */
  async undo({ what, id, undo }: Extract<Selection, { kind: 'deleted' }>) {
    if (!(await this.run(this.host.request('changes.undo', { undo })))) return
    if (what === 'pad') this.select({ kind: 'pad', id })
    else this.openChannel(id)
  }

  // ---- 按鈕 ----

  /** 再點一次已經選取的按鈕會關閉側欄。 */
  togglePad(id: string) {
    const { selection } = this
    this.select(selection?.kind === 'pad' && selection.id === id ? null : { kind: 'pad', id })
  }

  toggleCell(x: number, y: number) {
    const { selection } = this
    this.select(selection?.kind === 'newPad' && selection.x === x && selection.y === y ? null : { kind: 'newPad', x, y })
  }

  /** 收合按鈕區後看不到按鈕，側欄跟著關閉。 */
  padsClosed() {
    if (this.selection?.kind === 'pad' || this.selection?.kind === 'newPad') this.select(null)
  }

  async addPad(setup: Params<'pad.add'>) {
    const added = await this.run(this.host.request('pad.add', setup))
    if (!added) return
    this.padTab = 'function'
    this.select({ kind: 'pad', id: added.id })
  }

  updatePad(id: string, change: PadChange) {
    return this.run(this.host.request('pad.update', { id, ...change }))
  }

  /** 移動、縮放或對調；一次送出，兩顆按鈕才不會互相壓到。 */
  placePads(pads: Params<'pad.place'>['pads']) {
    return this.run(this.host.request('pad.place', { pads }))
  }

  async removePad(pad: Pad, name: string) {
    const removed = await this.run(this.host.request('pad.remove', { id: pad.id }))
    if (removed) this.select({ kind: 'deleted', what: 'pad', id: pad.id, name, undo: removed.undo })
  }
}
