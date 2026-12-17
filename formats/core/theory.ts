import { Unsupported, supported, check } from './diagnostics.js'
import type { Duration, Meter } from './model.js'

export const dynamics = 'pppp ppp pp p mp mf f ff fff ffff sf sfz sffz fp fz rfz'.split(' ')
export const tempoNames = 'tempo largo adagio andante moderato allegro presto rit rall accel aTempo tempoI'.split(
  ' ',
)

export const steps = 'CDEFGAB'
export const keys = [
  'Cb Gb Db Ab Eb Bb F C G D A E B F# C#'.split(' '),
  'Abm Ebm Bbm Fm Cm Gm Dm Am Em Bm F#m C#m G#m D#m A#m'.split(' '),
]

export function fifths(k: string) {
  const n = keys[+k.endsWith('m')].indexOf(k)
  supported(n >= 0, '不支持调号 ' + k)
  return n - 7
}
export function alter(k: string, step: string) {
  const f = fifths(k)
  return (f < 0 ? 'BEADGCF' : 'FCGDAEB').slice(0, Math.abs(f)).includes(step) ? Math.sign(f) : 0
}
export function meter(s: string): Meter {
  if (s === 'none' || s === 'free') return s
  const m = /^(\d+(?:\+\d+)*)\/(\d+)$/.exec(s)
  check(m, '无效拍号 ' + s)
  const groups = m[1].split('+', 129).map(Number),
    unit = +m[2]
  check(
    groups.every((n) => n >= 1) && groups.reduce((sum, n) => sum + n, 0) <= 128 &&
      unit >= 1 && unit <= 128 && Number.isInteger(Math.log2(unit)),
    '无效拍号 ' + s,
  )
  return { fixed: { groups, unit } }
}
export function meterText(m: Meter) {
  return typeof m === 'string' ? m : m.fixed.groups.join('+') + '/' + m.fixed.unit
}
export function lengthOf(d: Duration) {
  return (2 - 2 ** -d.dots) / d.unit
}
export function duration(n: number): Duration {
  for (let unit = 1; unit <= 128; unit *= 2)
    for (let dots = 0; dots <= 2; dots++) if (lengthOf({ unit, dots }) === n) return { unit, dots }
  throw new Unsupported('无法用单个普通或附点音符表示时值 ' + n)
}
