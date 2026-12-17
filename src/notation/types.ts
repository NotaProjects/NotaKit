export const clefs = ['treble', 'bass', 'alto', 'tenor', 'percussion'] as const
export type Clef = (typeof clefs)[number]
export type Display = 'staff' | 'mixed' | 'jianpu' | 'single'

export interface Header {
  view?: Display
  clef?: Clef
  time?: string
  key?: string
  hide?: string
  width?: string
  lineGap?: string
}
export interface Sign {
  id?: number
  name: string
  args: string[]
  edge?: 'open' | 'close' | 'bar'
}

export interface Notation {
  explicit: boolean
  header: Header
  // 纯符号或没有音符的谱面仍可带记号。
  tail: Sign[]
}

export type EventKind =
  'skip' | 'blank' | 'blankBar' | 'rhythm' | 'barRest' | 'multiRest' | 'repeatBeat' | 'repeatBar' | 'repeatBars'

export const major = 'Cb Gb Db Ab Eb Bb F C G D A E B F# C#'.split(' ')
export const minor = 'Abm Ebm Bbm Fm Cm Gm Dm Am Em Bm F#m C#m G#m D#m A#m'.split(' ')
export function fifthsOf(key: string) {
  return (key.endsWith('m') ? minor : major).indexOf(key) - 7
}
export function meter(time?: string) {
  if (!time || time === 'free') return
  const [num, den] = time.split('/')
  const groups = num.split('+').map(Number)
  const beats = groups.reduce((a, b) => a + b)
  return { groups, beats, unit: +den, length: (beats * 128) / +den }
}
export const topSteps: Record<Clef, number> = { treble: 38, bass: 26, alto: 32, tenor: 30, percussion: 32 }
export const sign = (name: string, args: string[] = [], edge?: Sign['edge']): Sign => ({ name, args, edge })
