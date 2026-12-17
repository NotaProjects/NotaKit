export const questions = [
  { title: '请补全旋律的最后两拍。', source: '[nota time=4/4] C4 D4 E4 G4 | F4 E4 D4/2 | E4 F4 G4 A4 | G4 E4' },
  { title: '请用简谱续写一个小节，以主音结束。', source: '[nota view=jianpu,key=C,time=4/4] C4 E4 G4 G4 | A4 G4 E4/2 | D4 F4 E4 D4 | _ |]' },
]

export const melody = `[nota time=4/4]
!mf C4/8 D4/8 E4 G4 E4 | F4/8 G4/8 A4 G4/2 | !slur{E4 D4 C4 D4} | E4 E4 D4/2 |
!lineBreak !p G4/8 A4/8 G4 E4 C4 | D4 E4 F4/2 | E4/8 F4/8 G4 D4 E4 | C4/1 |]`

export const inlineScores = [
  'C4 D4/8 E4/8 G4 E4', 'G4/8 A4/8 G4 E4 D4', 'G4 F4/8 E4/8 D4 C4',
  'C4 E4 G4/8 A4/8 G4', 'G4 F4 E4 D4',
]

export type Scene = {
  toolbar: boolean
  keyboard: boolean
} & (
  | { kind: 'exam'; questions: typeof questions; active: number }
  | { kind: 'floating'; source: string }
  | { kind: 'inline'; scores: string[] }
  | { kind: 'headless'; source: string }
)
