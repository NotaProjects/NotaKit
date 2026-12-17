import { supported } from './diagnostics.js'

export const byteLimit = 16 * 1024 * 1024
const eventLimit = 200_000

// 字符串按 UTF-8 计算，二进制输入按原文件大小计算（包括 UTF-16）。
export function checkSize(input: string | Uint8Array) {
  const fits = input.length <= byteLimit && (typeof input !== 'string' ||
    input.length * 3 <= byteLimit || new TextEncoder().encodeInto(input, new Uint8Array(byteLimit)).read === input.length)
  supported(fits, '乐谱文件超过 16 MiB')
}

export function checkEvents(count: number) {
  supported(count <= eventLimit, '乐谱事件数超过 ' + eventLimit)
}

export function checkNotes(count: number) {
  supported(count <= eventLimit, '乐谱音符数超过 ' + eventLimit)
}
