import { contextAt } from '../notation/context'
import { steps, type Pitch, type Score, type Step } from './score'

export const staffStep = (p: Pitch) => p.octave * 7 + steps.indexOf(p.step)
export function chordTone(pitches: readonly Pitch[] | undefined, pitch: Pitch) {
  return pitches?.find(p => p.step === pitch.step && p.octave === pitch.octave && p.alter === pitch.alter)
}
export const pitchName = (p: Pitch) => p.step + ['𝄫', '♭', '', '♯', '𝄪'][p.alter + 2] + p.octave

export function inKey(position: number, fifths: number): Pitch {
  const step = steps[((position % 7) + 7) % 7]
  const order = fifths < 0 ? 'BEADGCF' : 'FCGDAEB'
  const alter = order.slice(0, Math.abs(fifths)).includes(step) ? Math.sign(fifths) : 0
  return { step, octave: Math.floor(position / 7), alter }
}

export function degreeStep(degree: number, fifths: number): Step {
  return steps[(degree - 1 + fifths * 4 + 28) % 7]
}

export function nearby(score: Score, index: number, step: Step, above = false) {
  const { fifths, top } = contextAt(score, index - 1)
  const previous = score.notes
    .slice(0, index)
    .reverse()
    .find((n) => n.pitches.length)?.pitches
  const reference = previous ? staffStep(previous[previous.length - 1]) : top - 7
  const delta = (steps.indexOf(step) - (reference % 7) + 7) % 7
  if (above) return inKey(reference + (delta || 7), fifths)
  const distance = delta > 3 ? delta - 7 : delta
  const position = reference + distance
  // 四度和反向五度相邻。若四度会跨出常用音区，优先选择加线更少的五度。
  if (distance === -3 && position < top - 10 && reference >= top - 10) return inKey(position + 7, fifths)
  if (distance === 3 && position > top + 2 && reference <= top + 2) return inKey(position - 7, fifths)
  return inKey(position, fifths)
}

export const topLine = (clef: Score['clef']) => (clef === 'G' ? 38 : 26) // F5 / A3

export function semitone(pitch: Pitch, dir: 1 | -1): Pitch {
  const { step, alter, octave } = pitch
  if (alter === -2 * dir) return { step, octave, alter: -dir }
  if (alter === -dir) return { step, octave, alter: 0 }
  const adjacent = inKey(staffStep(pitch) + dir, 0)
  const half = (dir === 1 ? 'EB' : 'FC').includes(step)
  if (alter === 2 * dir) return { ...adjacent, alter: half ? 2 * dir : dir }
  if (alter === dir) return { ...adjacent, alter: half ? dir : 0 }
  return half ? adjacent : { step, octave, alter: dir }
}
