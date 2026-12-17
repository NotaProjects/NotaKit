import { supported, check } from '../core/diagnostics.js'
import type { Fraction } from '../core/model.js'
import type { Element } from './xml.js'

export function positive(n: number) {
  check(Number.isSafeInteger(n) && n > 0 && n <= 10000000, '时值或编号无效 ' + n)
  return n
}
// 512 个基础时值格再乘两层三连音的分母，避免 9:4 组内累计舍入。
export const ticksPerWhole = 512 * 9
export function ticks(node: Element, divisions: number) {
  const n = (positive(+node.value('duration')) * (ticksPerWhole / 4)) / divisions
  supported(Number.isSafeInteger(n) && n <= 65536 * 3, '暂不支持该时值或连音比例')
  return n
}
export function gcd(a: number, b: number): number {
  while (b) [a, b] = [b, a % b]
  return a
}
// cursor 按全音符的 1/4608 计，offset 按当前四分音符的 divisions 计。
export function textTime(cursor: number, offset: string, divisions: number): Fraction {
  const scale = 10 ** (offset.split('.')[1]?.length ?? 0)
  const num = cursor * divisions * scale + Math.round(Number(offset) * scale) * (ticksPerWhole / 4)
  const den = ticksPerWhole * divisions * scale
  check(Number.isSafeInteger(num) && num >= 0 && Number.isSafeInteger(den), '文字拍位超出范围')
  const common = gcd(num, den)
  return { num: num / common, den: den / common }
}
