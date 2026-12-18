import type { Beat, Pitch } from './score'
import type { Command } from './snapshot'
import type { Item } from '../notation/timeline'

export const remove = (mark: number): Command => ({ type: 'deleteMark', mark })
export const update = (id: number | undefined, kind: object): Command =>
  id ? { type: 'setMark', mark: id, kind } : { type: 'addMark', kind }
export const relation = (intent: { kind: string; [k: string]: unknown }): Command => ({ type: 'relation', intent })
export const point = (t: Item, name: string, args: string[] = [], mark?: number) =>
  relation({ kind: 'point', event: t.note.id, name, args, mark })
export const plain = ({ step, octave, alter }: Pitch) => ({ step, octave, alter })
export const setPitch = (note: number, pitch: Pitch): Command => ({ type: 'setPitch', note, pitch: plain(pitch) })
export const dynamic = (t: Item, name?: Beat['dynamic']) => relation({ kind: 'dynamic', event: t.note.id, name })
export const syllables = (start: number, texts: string[], verse?: number, end?: number) =>
  relation({ kind: 'lyrics', start, texts: Array.from(texts, text => text ?? ''), verse, end })
