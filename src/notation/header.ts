import { meter } from './types'
export const isTime = (s: string) =>
  s === 'free' || (/^[1-9]\d{0,2}(?:\+[1-9]\d{0,2})*\/(?:1|2|4|8|16|32|64|128)$/.test(s) && meter(s)!.beats <= 128)
export const isLength = (v: string) => /^(?:\d+(?:\.\d+)?)mm$/.test(v) && parseFloat(v) > 0 && parseFloat(v) <= 2000
