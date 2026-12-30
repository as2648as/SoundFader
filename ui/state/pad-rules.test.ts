import { expect, test } from 'vitest'
import type { Action, Fader, Group, Option, Snapshot } from './api.ts'
import { aimed, blanksOf, blockedMode, changeMode, moveUp, optionTemplate, parseTarget, targetKey, templates } from './pad-rules.ts'

const target = { type: 'faders' as const, ids: ['f1'] }
const mute = (value: 'on' | 'off' | 'toggle'): Action => ({ type: 'mute', target, value })
const adjust: Action = { type: 'adjust', target, by: -6 }
const command: Action = { type: 'command', command: 'app/restart' }
const NAMES = ['選項 1', '選項 2'] as const

const option = (id: string, risky: boolean, items = 2): Option => ({
  id,
  plugin: 'app',
  name: id,
  items: Array.from({ length: items }, (_, index) => ({ id: `i${index}`, name: `項目 ${index}`, shortName: null, off: false, hidden: false, listed: true, note: null, mark: null, group: null })),
  value: null,
  pending: false,
  targets: [],
  inTitle: false,
  shortName: null,
  icon: null,
  accent: false,
  displaySet: null,
  moves: false,
  risky,
  enabled: true,
})

test('按一下改成切換_切換靜音變成靜音，也不再要求確認', () => {
  const pad = { mode: 'tap' as const, confirm: true, actions: [mute('toggle'), adjust], options: [] }
  expect(changeMode(pad, 'toggle', NAMES)).toEqual({
    mode: 'toggle',
    confirm: false,
    actions: [mute('on'), adjust],
    options: [],
  })
})

test('改成多選項_動作放進第一個選項，拿掉增減音量', () => {
  const pad = { mode: 'tap' as const, confirm: false, actions: [adjust, mute('off')], options: [] }
  expect(changeMode(pad, 'multi', NAMES).options).toEqual([
    { name: '選項 1', actions: [mute('off')] },
    { name: '選項 2', actions: [] },
  ])
})

test('多選項改成按住_保留第一個選項的動作', () => {
  const options = [
    { name: 'a', actions: [mute('on')] },
    { name: 'b', actions: [mute('off')] },
  ]
  expect(changeMode({ mode: 'multi', confirm: false, actions: [], options }, 'hold', NAMES)).toEqual({
    mode: 'hold',
    confirm: false,
    actions: [mute('on')],
    options: [],
  })
})

test('有指令的按鈕_只能按一下', () => {
  expect(['tap', 'toggle', 'hold', 'multi'].map((mode) => blockedMode([command], mode as 'tap', {}))).toEqual([
    null,
    'command',
    'command',
    'command',
  ])
})

test('有風險的選項_不能用按住', () => {
  const options = { 'app/rate': option('app/rate', true) }
  const action: Action = { type: 'option', option: 'app/rate', item: 'i0' }
  expect([blockedMode([action], 'toggle', options), blockedMode([action], 'hold', options)]).toEqual([null, 'risky'])
})

test('動作的對象_轉成選單的值後可以還原', () => {
  const targets = [
    { type: 'masters' as const },
    { type: 'source' as const, id: 'app/mic:1' },
    { type: 'identity' as const, id: 'app/player' },
    { type: 'faders' as const, ids: ['f1'] },
  ]
  expect(targets.map((one) => parseTarget(targetKey(one)))).toEqual(targets)
})

test('插件的選項超過 8 個項目_只帶入前 8 個', () => {
  const { options } = optionTemplate(option('app/effect', false, 10), ({ name }) => name as string)
  expect(options).toHaveLength(8)
  expect(options[7]).toEqual({ name: '項目 7', actions: [{ type: 'option', option: 'app/effect', item: 'i7' }] })
})

/** 目前輸出有兩支推桿；`master` 是有沒有可以調整的總推桿。 */
function named(master: boolean) {
  const members = [...(master ? ['out'] : []), 'a', 'b']
  const faders = Object.fromEntries(members.map((id) => [id, { id, master: id === 'out', range: { min: -60, max: 0 }, mute: false } as unknown as Fader]))
  return templates({ faders } as Snapshot, { faders: members } as Group, ['日常', '會議', '夜間'])
}

test('按鈕範本_不依推桿的順序帶入對象，只有總推桿直接帶入', () => {
  const blanks = Object.entries(named(true)).map(([name, template]) => [name, blanksOf(template).map(({ type }) => type)])
  expect(Object.fromEntries(blanks)).toEqual({ blank: [], multi: ['mute'], meeting: ['mute', 'volume'], talk: ['mute'], duck: ['adjust'], night: [] })
  expect(blanksOf(named(false).night).map(({ type }) => type)).toEqual(['volume'])
})

test('多選項範本_選一次對象就填進每個選項，總推桿不變', () => {
  const { options } = aimed(named(true).multi, { mute: { type: 'masters' }, volume: { type: 'masters' } })
  const targets = options.map(({ actions }) => actions.map((action) => 'target' in action && targetKey(action.target)))
  expect(targets).toEqual(Array(3).fill(['fader:out', 'masters']))
})

test('動作往上移_和前一個對調', () => {
  expect(moveUp(['a', 'b', 'c'], 2)).toEqual(['a', 'c', 'b'])
})
