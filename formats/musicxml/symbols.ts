import type { Note, Line } from '../core/model.js'

export const clefs: Record<string, string> = {
  Treble: 'G2',
  Bass: 'F4',
  Alto: 'C3',
  Tenor: 'C4',
  Percussion: 'percussion2',
}
export const styles: Record<string, Line> = {
  'light-heavy': 'Final',
  'light-light': 'Double',
  regular: 'Single',
  dashed: 'Dashed',
  none: 'Hidden',
}
export const types = ['whole', 'half', 'quarter', 'eighth', '16th', '32nd', '64th', '128th']

export const heads: Record<string, Note['head']> = {
  'circle-x': 'circleX',
  'slash diamond': 'slashDiamond',
  normal: 'normal',
  x: 'x',
  diamond: 'diamond',
  triangle: 'triangle',
  square: 'square',
  slash: 'slash',
  plus: 'plus',
}
export const symbols: Record<string, Record<string, string>> = {
  articulations: {
    staccato: 'staccato',
    staccatissimo: 'staccatissimo',
    accent: 'accent',
    'strong-accent': 'marcato',
    tenuto: 'tenuto',
    'breath-mark': 'breath',
    caesura: 'caesura',
  },
  ornaments: {
    'trill-mark': 'trill',
    mordent: 'mordent',
    'inverted-mordent': 'invertedMordent',
    turn: 'turn',
    'inverted-turn': 'invertedTurn',
  },
  technical: { 'up-bow': 'upBow', 'down-bow': 'downBow' },
}
