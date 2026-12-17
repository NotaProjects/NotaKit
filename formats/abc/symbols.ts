import { dynamics, tempoNames } from '../core/theory.js'

export const navigation: Record<string, string> = { fine: 'fine', 'D.C.': 'dc', 'D.C.alfine': 'dcAlFine' }
export const signs: Record<string, string> = {
  '.': 'staccato',
  H: 'fermata',
  L: 'accent',
  M: 'mordent',
  P: 'invertedMordent',
  T: 'trill',
  u: 'upBow',
  v: 'downBow',
  '>': 'accent',
  upbow: 'upBow',
  downbow: 'downBow',
  invertedfermata: 'fermataBelow',
  ...Object.fromEntries(
    [
      ...dynamics,
      ...tempoNames,
      'staccato',
      'tenuto',
      'accent',
      'marcato',
      'fermata',
      'trill',
      'turn',
      'mordent',
      'breath',
      'arpeggio',
    ].map((k) => [k, k]),
  ),
}
