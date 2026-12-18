import type { Score } from '../core/score'

export interface TupletInfo {
  id: number
  first: number
  last: number
  count: number
  normal: number
  unit: number
  bracket: boolean | null
  remaining: { num: number; den: number }
  extendReason: string | null
}

export interface Tuplets {
  existing: TupletInfo | null
  adjacent: TupletInfo | null
  resume: number | null
}

// 仅在交互边界把引擎的事件 ID 转成前端光标位置。
export function tuplets(score: Score, groups: Tuplets) {
  function display(group: TupletInfo | null) {
    if (!group) return
    const first = score.timeline.byId.get(group.first)!.index
    const last = score.timeline.byId.get(group.last)!.index
    // missing 用组内书写单位展示，是否允许吸收下一音只看引擎诊断。
    const missing = group.remaining.num * group.unit / group.remaining.den
    return { ...group, remaining: { ...group.remaining }, first, last, missing, canExtend: !group.extendReason }
  }
  return { existing: display(groups.existing), adjacent: display(groups.adjacent) }
}
