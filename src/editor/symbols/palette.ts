import { dynamics, allDurations, expressions, navigation, markGroups, ornaments } from '../api'
import { descriptions } from '../marks/catalog'

// 只列出可独立存在的记号。跨音连线、房号和连音组需要音乐事件。
export const symbolGroups: Record<string, string[]> = {
  常用: ['quarterRest','eighthRest','fermata','accent','staccato','treble','bass','alto','repeatStart','repeatEnd','segno','coda'],
  时值: [...allDurations.map(d => d+'Note'), ...allDurations.map(d => d+'Rest')],
  力度: [...dynamics],
  [markGroups.playing]: [...Object.keys(ornaments), 'arpeggio'],
  [markGroups.repeats]: ['repeatStart', 'repeatEnd', ...Object.keys(navigation)],
  [markGroups.tempo]: Object.keys(expressions),
  谱号: ['treble', 'bass', 'alto', 'sharp', 'flat', 'natural', 'dot', 'cross'],
}
export const symbolLabels: Record<string,string> = { ...descriptions, dot:'附点', cross:'叉形音头' }
export const symbolGlyphs: Record<string,string> = {
  treble:'\uE050', bass:'\uE062', alto:'\uE05C', repeatStart:'\uE040', repeatEnd:'\uE041',
  sharp:'\uE262', flat:'\uE260', natural:'\uE261', dot:'\uE1E7', cross:'\uE0A9', arpeggio:'\uEAA9',
}
for (const [i, duration] of allDurations.entries()) {
  symbolGlyphs[duration + 'Note'] = String.fromCharCode(i === 7 ? 0xe1d2 : 0xe1df - 2*i)
  symbolGlyphs[duration + 'Rest'] = String.fromCharCode(0xe4ea - i)
}
