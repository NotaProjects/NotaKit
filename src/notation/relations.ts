import type { Score } from '../core/score'
import type { Boundary, Command, Line, Music } from '../core/snapshot'
import { remove, update } from '../core/commands'
import type { Item } from './timeline'

const lines: Record<string, Line> = {
  '': 'Omitted',
  '|': 'Single',
  '||': 'Double',
  '|]': 'Final',
  '!hiddenBar': 'Hidden',
  '!dashedBar': 'Dashed',
}
export function lineName(line: Line) {
  if (typeof line === 'string') return Object.keys(lines).find((k) => lines[k] === line)
  return line.Repeat.end ? (line.Repeat.start ? ':|:' : ':|') : '|:'
}
export function boundaryCommand(b: Boundary, value: string): Command {
  const line = lines[value] ?? {
    Repeat: { start: value.endsWith(':'), end: value.startsWith(':') ? Number(value.split('x')[1] ?? 2) : undefined },
  }
  return { type: 'setBoundary', boundary: b.id, line }
}
export function jump(m: Music, measure: number, name: string, args: string[]) {
  const find = (type: string, label?: string) => {
    const match = m.marks.find(({ kind: { Navigation: n } }) => n?.name === type && (n.label ?? undefined) === label)
    if (!match) throw Error('请先添加对应的 ' + type + ' 记号')
    return match.id
  }
  const destination = ['segno', 'coda'].includes(name)
  const anchor = destination ? { Start: measure } : { End: measure }
  const target = name.startsWith('ds') ? find('segno', args[0]) : undefined
  const coda = name.endsWith('Coda') ? find('coda', args.at(-1)) : undefined
  return update(undefined, { Navigation: { name, anchor, target, coda, label: destination ? args[0] : undefined } })
}

export function ties(score: Score, item: Item, part?: string): Command[] {
  const { pitches } = item.note
  const next = score.timeline.items[item.index + 1]
  if (!pitches.length) throw Error('请选择有音高的音符')
  const available = next?.voice === item.voice ? [...next.note.pitches] : []
  const out: Command[] = []
  for (const [i, p] of pitches.entries()) {
    const at = available.findIndex((q) => q.step === p.step && q.octave === p.octave && q.alter === p.alter)
    const q = at >= 0 ? available.splice(at, 1)[0] : undefined
    if (part !== undefined && i !== Number(part)) continue
    const old = score.snapshot.score.body.Music!.marks.find((m) => m.kind.Tie?.from === p.id)
    if (old) out.push(remove(old.id))
    else if (q) out.push(update(undefined, { Tie: { from: p.id, to: q.id } }))
    else throw Error('下一音中没有对应的同音高音符')
  }
  return out
}
