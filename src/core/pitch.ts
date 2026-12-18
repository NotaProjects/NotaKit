import { pitch_input, semitone as moveSemitone, staff_pitch } from '@engine/nota_wasm'
import { inputContext } from '../notation/context'
import type { Editor } from './edit'
import { steps, type Pitch, type Step } from './score'

export const staffStep = (p: Pitch) => p.octave * 7 + steps.indexOf(p.step)
export function chordTone(pitches: readonly Pitch[] | undefined, pitch: Pitch) {
  return pitches?.find(p => p.step === pitch.step && p.octave === pitch.octave && p.alter === pitch.alter)
}
export const pitchName = (p: Pitch) => p.step + ['𝄫', '♭', '', '♯', '𝄪'][p.alter + 2] + p.octave

export function inKey(position: number, fifths: number): Pitch {
  return JSON.parse(staff_pitch(position, fifths))
}

export function nearby(editor: Editor, step: Step | number, above = false): Pitch {
  const { key, top, reference } = inputContext(editor, above)
  const name = typeof step === 'number' ? { Degree: step } : { Step: step }
  return JSON.parse(pitch_input(key, top, reference, JSON.stringify(name), above))
}

export function semitone(pitch: Pitch, dir: 1 | -1): Pitch {
  return JSON.parse(moveSemitone(JSON.stringify(pitch), dir))
}
