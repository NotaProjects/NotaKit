import { lengths, maxBeats, signatures, steps } from './tables.js'
import { Unsupported, supported, check } from './diagnostics.js'
import type { Duration, Meter } from './model.js'

export const dynamics = 'pppp ppp pp p mp mf f ff fff ffff sf sfz sffz fp fz rfz'.split(' ')
export const tempoNames = 'tempo largo adagio andante moderato allegro presto rit rall accel aTempo tempoI'.split(
  ' ',
)

export { steps }
export const keys = [signatures.map(k => k.major), signatures.map(k => k.minor)]

export function fifths(k: string) {
  const n = keys[+k.endsWith('m')].indexOf(k)
  supported(n >= 0, '不支持调号 ' + k)
  return n - 7
}
export function alter(k: string, step: string) {
  const index = steps.indexOf(step)
  check(index >= 0 && step.length === 1, '无效音名 ' + step)
  return signatures[fifths(k) + 7].alters[index]
}
export function meter(s: string): Meter {
  if (s === 'none' || s === 'free') return s
  const m = /^(\d+(?:\+\d+)*)\/(\d+)$/.exec(s)
  check(m, '无效拍号 ' + s)
  const groups = m[1].split('+', maxBeats + 1).map(Number),
    unit = +m[2]
  check(
    groups.every((n) => n >= 1) && groups.reduce((sum, n) => sum + n, 0) <= maxBeats &&
      !!lengths[Math.log2(unit)],
    '无效拍号 ' + s,
  )
  return { fixed: { groups, unit } }
}
export function meterText(m: Meter) {
  return typeof m === 'string' ? m : m.fixed.groups.join('+') + '/' + m.fixed.unit
}
export function lengthOf(d: Duration) {
  const length = lengths[Math.log2(d.unit)]?.[d.dots]
  supported(length !== undefined, '不支持该时值或附点数')
  return length
}

const durations = new Map(lengths.flatMap((row, power) =>
  row.map((n, dots) => [n, { unit: 2 ** power, dots }] as const)))

export function duration(n: number): Duration {
  const d = durations.get(n)
  if (d) return { ...d }
  throw new Unsupported('无法用单个普通或附点音符表示时值 ' + n)
}
