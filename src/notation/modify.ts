import { unitOf, type Score } from '../core/score'
import { pitchName } from '../core/pitch'
import type { Command } from '../core/snapshot'
import { point, remove, update } from '../core/commands'
import { navigation } from './commands'
import { boundaryCommand, jump, ties } from './relations'
export { boundaryCommand, lineName } from './relations'

interface Entry {
  name: string
  args: string[]
  remove: Command[]
}
export function marksAt(score: Score, index: number): Entry[] {
  const item = score.timeline.items[index]
  if (!item) return []
  const entries: Entry[] = []
  const bar = score.timeline.bars[item.bar]
  for (const { name, args, id } of item.marks) {
    if (name === 'toKey' || name === 'toTime') {
      entries.push({ name, args, remove: [{ type: name === 'toKey' ? 'clearKey' : 'clearMeter', measure: bar.id }] })
    } else if (id) {
      const group = ['multiRest', 'repeatBars'].includes(name)
      const tone = name === 'finger' ? score.snapshot.score.body.Music?.marks.find(m => m.id === id)?.kind.Finger?.note : undefined
      const pitch = tone && item.note.pitches.find(p => p.id === tone)
      entries.push({ name, args: pitch ? [pitchName(pitch), ...args] : args, remove: [group ? { type: name === 'repeatBars' ? 'deleteGroup' : 'ungroup', group: id } : remove(id)] })
    }
  }
  for (const {
    mark: { name, args, id },
  } of item.ranges) {
    const group = ['tuplet', 'tremolo'].includes(name)
    entries.push({ name: name + '*', args, remove: [group ? { type: 'ungroup', group: id } : remove(id!)] })
  }
  for (const p of item.note.pitches) {
    if (p.accidental !== 'Auto')
      entries.push({
        name: p.accidental === 'Force' ? 'accidental' : 'courtesy',
        args: [p.step],
        remove: [{ type: 'setAccidental', note: p.id, accidental: 'Auto' }],
      })
  }
  if (item.note.doubleDot)
    entries.push({
      name: 'doubleDot',
      args: [],
      remove: [{ type: 'setDuration', event: item.note.id, duration: { unit: unitOf(item.note.duration), dots: 0 } }],
    })
  if (bar.pickup)
    entries.push({ name: 'pickup', args: [], remove: [{ type: 'setPickup', measure: bar.id, pickup: false }] })
  if (bar.right.flow !== 'Auto')
    entries.push({
      name: bar.right.flow === 'Line' ? 'lineBreak' : 'pageBreak',
      args: [],
      remove: [{ type: 'setBoundary', boundary: bar.right.id, flow: 'Auto' }],
    })
  return entries
}

// 面板只把选区和输入映射为命令，模型约束、重排和撤销均在会话内完成。
export function addMark(
  score: Score,
  index: number,
  last: number,
  choice: string,
  args: string[],
  tone?: number
): Command[] {
  const name = choice.replace(/\*$/, '')
  const { items, bars, parts } = score.timeline
  const t = items[index]
  if (!t) throw Error('请先选音')
  const bar = bars[t.bar],
    measure = bar.id,
    voice = t.voice
  const start = t.note.id,
    end = items[last].note.id
  const note = t.note.pitches.find((p) => p.id === tone) ?? t.note.pitches[0]
  const m = score.snapshot.score.body.Music!
  const duration = { unit: unitOf(t.note.duration), dots: t.note.doubleDot ? 2 : Number(t.note.dotted) }
  const selected = items.slice(index, last + 1)
  switch (name) {
    case 'copy':
      return [{ type: 'copyRange', start, end, at: { after: end } }]
    case 'barRest':
    case 'blankBar':
    case 'repeatBar':
      return [{ type: 'fillBar', measure, voice, kind: name }]
    case 'multiRest':
    case 'repeatBars':
      return [
        {
          type: 'fillBars',
          start: measure,
          voice,
          count: +args[0],
          kind: name === 'multiRest' ? 'MultiRest' : 'RepeatBars',
        },
      ]
    case 'blank':
    case 'rhythm':
    case 'repeatBeat':
    case 'skip':
      return [
        {
          type: 'replace',
          event: start,
          input: { kind: name, duration: name === 'repeatBeat' ? undefined : duration },
        },
      ]
    case 'tie':
      return ties(score, t, args[0])
    case 'finger':
      if (!note) throw Error('指法需要选中一个音高')
      return [update(m.marks.find(k => k.kind.Finger?.note === note.id)?.id, { Finger: { note: note.id, text: args[0] } })]
    case 'accidental':
    case 'courtesy':
      if (!note) throw Error('请先选择有音高的音符')
      if (name === 'accidental' && args[0] !== ['bb', 'b', 'n', '#', '##'][note.alter + 2])
        throw Error('记号与音高不符，请先修改音高')
      return [{ type: 'setAccidental', note: note.id, accidental: name === 'courtesy' ? 'Courtesy' : 'Force' }]
    case 'doubleDot':
      return [{ type: 'setDuration', event: start, duration: { ...duration, dots: 2 } }]
    case 'pickup':
      return [{ type: 'setPickup', measure, pickup: true }]
    case 'lineBreak':
    case 'pageBreak':
      return [{ type: 'setBoundary', boundary: bar.right.id, flow: name === 'lineBreak' ? 'Line' : 'Page' }]
    case 'times':
      return [boundaryCommand(bar.right, ':|x' + args[0])]
    case 'grace':
    case 'afterGrace':
      return [{ type: 'makeGrace', start, end, after: name === 'afterGrace' }]
    case 'ending':
      return [
        update(undefined, {
          Ending: { start: bar.left.id, end: bars[items[last].bar].right.id, passes: args.map(Number) },
        }),
      ]
    case 'lyric':
      return args.map((text, i) => {
        const verse = i + 1
        const old = m.marks.find(k => k.kind.Lyric?.start === start && k.kind.Lyric.verse === verse)
        return update(old?.id, {
          Lyric: { ...old?.kind.Lyric, start, end: start === end ? undefined : end, verse, text },
        })
      })
    case 'voice':
      return [{ type: 'splitVoice', start, end, name: args[0] }]
    case 'staff':
      return [
        {
          type: 'splitVoice',
          start,
          end,
          name: 'v1',
          staff: { name: args[0], clef: args[1][0].toUpperCase() + args[1].slice(1) },
        },
      ]
    case 'group':
      return [{ type: 'groupStaves', staves: [...new Set(selected.map((x) => x.staffId))], brace: args[0] === 'brace' }]
    case 'onStaff': {
      const staff = parts.find((p) => p.name === args[0])?.id
      if (!staff) throw Error('目标谱表不存在')
      return selected.map((x) => ({
        type: 'setStaff',
        event: x.note.id,
        staff: x.owner === args[0] ? undefined : staff,
      }))
    }
    case 'below':
      return [point(t, 'text', [...args, 'below'])]
  }
  if (name.includes('|') || name.endsWith('Bar')) return [boundaryCommand(name === '|:' ? bar.left : bar.right, name)]
  if (name in navigation) return [jump(m, measure, name, args)]
  if (choice === 'tremolo*') return [{ type: 'tremolo', start, end, strokes: +args[0] }]
  if (choice.endsWith('*')) return [update(undefined, { Range: { name, start, end, args } })]
  return [point(t, name, args, t.marks.find((x) => x.name === name)?.id)]
}
