import type { Boundary, Command, Line } from '../core/snapshot'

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
