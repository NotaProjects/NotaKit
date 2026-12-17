import type { Beat, Pitch } from './score'
import type { Command } from './snapshot'
import type { Item } from '../notation/timeline'
import { dynamics } from './score'

export const remove = (mark: number): Command => ({ type: 'deleteMark', mark })
export const update = (id: number | undefined, kind: object): Command =>
  id ? { type: 'setMark', mark: id, kind } : { type: 'addMark', kind }
export const point = (t: Item, name: string, args: string[] = [], id?: number) => {
  const tempo = [
    'tempo',
    'largo',
    'adagio',
    'andante',
    'moderato',
    'allegro',
    'presto',
    'rit',
    'rall',
    'accel',
    'aTempo',
    'tempoI',
  ]
  const scope = tempo.includes(name)
    ? 'Global'
    : ['pedal', 'pedalUp', 'toClef'].includes(name)
      ? { Staff: t.ownerId }
      : { Voice: t.voice }
  const anchor = ['breath', 'caesura', 'pedalUp'].includes(name) ? { After: t.note.id } : { Before: t.note.id }
  return update(id, { Point: { name, args, anchor, scope } })
}
export const plain = ({ step, octave, alter }: Pitch) => ({ step, octave, alter })
export const setPitch = (note: number, pitch: Pitch): Command => ({ type: 'setPitch', note, pitch: plain(pitch) })
export function dynamic(t: Item, name?: Beat['dynamic']): Command[] {
  const id = t.marks.find((m) => dynamics.some((d) => m.name === d))?.id
  return name ? [point(t, name, [], id)] : id ? [remove(id)] : []
}
export function syllables(
  t: Item,
  lyrics: string[],
  scoreMarks: { id: number; kind: { Lyric?: { verse: number; start: number } } }[]
): Command[] {
  const start = t.note.id
  return lyrics.flatMap((text, i) => {
    const old = scoreMarks.find((m) => m.kind.Lyric?.start === start && m.kind.Lyric.verse === i + 1)
    return text
      ? [update(old?.id, { Lyric: { ...old?.kind.Lyric, start, verse: i + 1, text } })]
      : old
        ? [remove(old.id)]
        : []
  })
}
