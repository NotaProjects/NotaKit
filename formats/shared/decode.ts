import { checkSize } from '../core/limits.js'

export function decode(input: string | Uint8Array) {
  checkSize(input)
  if (typeof input === 'string') return input.replace(/^\uFEFF/, '')
  const enc =
    input[0] === 254 && input[1] === 255
      ? 'utf-16be'
      : (input[0] === 255 && input[1] === 254) || input[1] === 0
        ? 'utf-16le'
        : 'utf-8'
  return new TextDecoder(enc, { fatal: true }).decode(input)
}
