import type { Score } from '../core/score'
export function tupletAt(s: Score, index: number) {
  const group = s.timeline.items[index]?.ranges.find((r) => r.mark.name === 'tuplet')
  if (!group) return
  const { mark, first, last, missing, unit } = group
  const next = s.timeline.items[last + 1]
  return {
    id: mark.id!,
    bracket: group.bracket,
    first,
    last,
    count: +mark.args[0],
    normal: +mark.args[1],
    unit,
    missing,
    canExtend: !!missing && next?.bar === s.timeline.items[last].bar && next.lane === s.timeline.items[last].lane,
  }
}
