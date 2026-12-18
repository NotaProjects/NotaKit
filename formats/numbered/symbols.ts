import { dynamics, fifths } from '../core/theory.js'
import { signatures } from '../core/tables.js'

export function tonic(k: string) {
  return signatures[fifths(k) + 7].tonic
}

export const fanMarks: Record<string, string> = {
  yc: 'fermata',
  ycy: 'fermataBelow',
  bc: 'tenuto',
  zy: 'accent',
  dy: 'staccato',
  hx: 'breath',
  sby: 'invertedMordent',
  xby: 'mordent',
  tr: 'trill',
  sg: 'upBow',
  xg: 'downBow',
  arp: 'arpeggio',
  rit: 'rit',
  atempo: 'aTempo',
  cresc: 'cresc',
  dim: 'dim',
  ...Object.fromEntries(dynamics.map((d) => [d, d])),
}
export const jpMarks: Record<string, string> = {
  DunYin: 'staccato',
  BoYin: 'mordent',
  YanYin: 'fermata',
  Fermata: 'fermata',
  ZhongYin: 'accent',
}
