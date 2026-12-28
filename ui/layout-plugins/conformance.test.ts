/** 自動檢查每一種已登記的排法，新增時不必改這裡；另外加上用到每一種動作的測試用排法。 */
import { describe, expect, test } from 'vitest'
import { runChange } from '../layout/arranging.ts'
import type { Input, LayoutPlugin } from './api.ts'
import { actionsFor, applied, brokenCases, casesFor, measured, resultProblem, type Case } from './conformance.ts'
import { LAYOUT_PLUGINS } from './index.ts'
import { createTestCells } from './test-cells.ts'

/** 傳入凍結的內容，改到就會拋出錯誤。 */
function frozen<T>(value: T): T {
  if (value !== null && typeof value === 'object') {
    Object.values(value).forEach(frozen)
    Object.freeze(value)
  }
  return value
}

const json = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T

/** 有問題的情境與原因；一次列出全部，才看得出規律。 */
function problems(cases: Case[], check: (input: Input) => string | null): string[] {
  return cases.flatMap(({ name, input }) => {
    try {
      const problem = check(frozen(input))
      return problem === null ? [] : [`${name}：${problem}`]
    } catch (error) {
      return [`${name}：${String(error)}`]
    }
  })
}

const arrange = (plugin: LayoutPlugin, input: Input) => {
  const result = plugin.arrange(input)
  return resultProblem(plugin, input, result)
}

test('排法的代號_沒有重複', () => {
  const ids = LAYOUT_PLUGINS.map(({ id }) => id)
  expect(new Set(ids).size).toBe(ids.length)
})

describe.each([...LAYOUT_PLUGINS, createTestCells()].map((plugin) => [plugin.id, plugin] as const))('排法 %s', (id, plugin) => {
  const cases = casesFor(plugin)
  /** 編輯與壞掉的內容每種輸入都要跑很多次，挑一部分。 */
  const few = cases.filter((_, index) => index % 7 === 0)

  test('宣告的內容_可以存檔與顯示', () => {
    expect(plugin.api).toBe(1)
    expect(id).toMatch(/^[a-z0-9-]{1,32}$/)
    expect(plugin.name.en).not.toBe('')
    const keys = (plugin.options ?? []).map(({ key }) => key)
    expect(new Set(keys).size).toBe(keys.length)
    for (const option of plugin.options ?? []) {
      if (option.type === 'choice') expect(option.choices.map(({ value }) => value)).toContain(option.default)
    }
    const { move, resize, direction, reset } = plugin.edit ?? {}
    if (move === 'free' || resize || direction || reset) expect(plugin.change).toBeDefined()
  })

  test('各種大小、方向、折疊與選項_不重疊、不超出、保留順序，也不修改輸入', () => {
    expect(problems(cases, (input) => arrange(plugin, input))).toEqual([])
  })

  test('量到的高度和估計不同_寬度與呈現方式不變，結果仍然正確', () => {
    const shape = (input: Input) => {
      const { boxes } = plugin.arrange(input)
      return input.groups.map((one) => `${boxes[one.id].width} ${boxes[one.id].form}`)
    }
    const check = (input: Input) => {
      const actual = frozen(measured(input))
      const same = shape(input).join() === shape(actual).join()
      return same ? arrange(plugin, actual) : '寬度或呈現方式改變了'
    }
    expect(problems(cases, check)).toEqual([])
  })

  test('重複執行與經過 JSON_結果相同', () => {
    const check = (input: Input) => {
      const result = plugin.arrange(input)
      expect(plugin.arrange(json(input))).toEqual(result)
      expect(json(result)).toEqual(result)
      return null
    }
    expect(problems(cases, check)).toEqual([])
  })

  test('存的內容壞掉_仍然排得出來', () => {
    expect(problems(few.flatMap(brokenCases), (input) => arrange(plugin, input))).toEqual([])
  })

  test.runIf(plugin.change)('每一種編輯動作_結果可以存檔，套用後仍然正確', () => {
    const check = (input: Input) => {
      for (const action of actionsFor(plugin, input)) {
        const change = runChange(plugin, input, frozen(action))
        expect(plugin.change!(json(input), action), JSON.stringify(action)).toEqual(plugin.change!(input, action))
        const problem = arrange(plugin, frozen(applied(input, change)))
        if (problem) return `${JSON.stringify(action)} ${problem}`
      }
      return null
    }
    expect(problems([...few, ...few.slice(0, 20).flatMap(brokenCases)], check)).toEqual([])
  })
})
