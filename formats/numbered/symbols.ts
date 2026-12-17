import { dynamics, fifths } from '../core/theory.js'

// 与 NotaScore 的 degree_pitch 一致，B 调无点 1 位于第三组。
export function tonic(k: string) {
  const n = (4 * fifths(k) + 35) % 7
  return n === 6 ? -1 : n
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
