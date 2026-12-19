import { PageLayout, type Session } from '@engine/nota_wasm'
import type { Timeline } from '../notation/timeline'
import type { Command } from '../core/snapshot'
import type { Score } from '../core/score'
import { encodeOptions, type RenderOptions } from './input'
import { getEngine } from './host'

export type View = 'staff' | 'original' | 'mixed' | 'single'
export interface Hit {
  hdr?: string
  el: number
  up: number
  id?: { kind: string; id?: number; verse?: number; measure?: number; edge?: string }
  ink?: [number, number, number, number]
  data?: { firstBar?: number; lastBar?: number; courtesyTime?: boolean; cx?: number; measureId?:number; voiceId?:number; markId?:number; noteId?:number; heads?:{id:number;x:number;y:number}[] }
  m?: [number, number, number, number, number, number]
}
export interface LayoutSize {
  availableWidthPt: number
  requiredWidthPt: number
  overflowPt: number
  overflowMessage?: string
}
export interface LayoutResult {
  /** 编辑视图的单页更新。svg 仅包含该页，hits 和 pages 仍为整谱。页码从 0 开始。 */
  updatedPage?: number
  pageOffsets?: { hit: number; el: number }[]
  hits?: Hit[]
  size: LayoutSize
  pages?: number[]
  svg: string
  ptPerUnit: number
}
export interface Fragment extends LayoutResult {
  hits: Hit[]
  timeline: Timeline
  issues: BeatIssue[]
}
export interface BeatIssue {
  measureIndex: number
  want: number
  got: number
  unit?: number
  ids: number[]
  voice?: number
}

// 每个视图保留上一版纸面坐标。屏幕平移只改显示副本，超宽定位始终使用纸面坐标。
export class PagedLayout {
  readonly engine = new PageLayout()
  private previous?: Pick<LayoutResult, 'pageOffsets' | 'hits'>

  restore(result: Pick<LayoutResult, 'updatedPage' | 'pageOffsets' | 'hits'>) {
    const page = result.updatedPage
    const offsets = result.pageOffsets
    const prior = this.previous
    if (page !== undefined) {
      const old = prior?.pageOffsets
      const hits = prior?.hits
      if (!hits || !old || !offsets || old.length !== offsets.length || !offsets[page] || old[page].hit !== offsets[page].hit)
        throw Error('无法匹配上一次排版的命中表')
      const merged = hits.slice(0, offsets[page].hit).concat(result.hits ?? [])
      // 改音可能增加加线、升降号等图元。后续页的元素序号和父记录序号分别平移。
      const next = offsets[page + 1]
      if (next) {
        const before = old[page + 1]
        const el = next.el - before.el
        const up = next.hit - before.hit
        if (merged.length !== next.hit) throw Error('更新页的命中记录不完整')
        for (let i = before.hit; i < hits.length; i++) {
          const h = hits[i]
          merged.push(el || up ? {
            ...h,
            el: h.el < 0 ? h.el : h.el + el,
            up: h.up < 0 ? h.up : h.up + up,
          } : h)
        }
      }
      result.hits = merged
    }
    this.previous = offsets ? { pageOffsets: offsets, hits: result.hits } : undefined
  }
}

export function layout(session: Session, score: Score, view: View, options: RenderOptions, preview?: Command, cache?: PagedLayout): Fragment {
  const mode = view === 'original' ? 'jianpu' : view
  const settings = encodeOptions({ ...options, mode })
  const engine = getEngine()
  const result = cache && !preview
    ? decodeLayout(cache.engine.layout(engine, session, settings), cache)
    : decodeLayout(engine.layout(session, settings, preview && JSON.stringify(preview)))
  if (!('hits' in result) || !Array.isArray(result.hits)) throw Error('无法定位谱面元素')
  return { ...result, hits: result.hits, timeline: score.timeline, issues: score.timeline.issues }
}

export function decodeLayout(json: string, cache?: PagedLayout): LayoutResult {
  const { availableWidthPt, requiredWidthPt, ...result } = JSON.parse(json)
  cache?.restore(result)
  const overflowPt = Math.max(0, requiredWidthPt - availableWidthPt)
  const size: LayoutSize = { availableWidthPt, requiredWidthPt, overflowPt }
  if (overflowPt > 0) {
    // 先消除单位换算的浮点尾差，避免 49.20000000000001 被向上取到 49.3。
    const mm = Math.ceil(Number((overflowPt * 25.4 / 72 * 10).toPrecision(12))) / 10
    size.overflowMessage = overflowLocation(result.hits, result.pages) + '超出栏宽 ' + mm + ' mm'
  }
  return { ...result, size }
}

// 整谱宽度取各页墨迹宽度的最大值。只比较顶层元素，避免把双谱表算成两行。
function overflowLocation(hits: Hit[] = [], pages: number[] = []): string {
  const bounds = new Map<number, { left: number; right: number; index: number; line: number }>()
  const lines = new Map<number, number>()
  hits.forEach(({ up, ink, id }, index) => {
    if (up !== -1 || !ink) return
    let page = 0
    while (page + 1 < pages.length && pages[page + 1] <= ink[1]) page++
    const line = (lines.get(page) ?? 0) + Number(id?.kind === 'system')
    lines.set(page, line)
    const prev = bounds.get(page)
    const left = Math.min(prev?.left ?? Infinity, ink[0])
    if (!prev || ink[2] > prev.right) bounds.set(page, { left, right: ink[2], index, line })
    else prev.left = left
  })
  const widest = [...bounds].sort(([, a], [, b]) => (b.right - b.left) - (a.right - a.left))[0]
  if (!widest) return '谱面'
  const [page, { index, line, right }] = widest
  const hit = hits[index]
  const prefix = pages.length > 1 ? `第 ${page + 1} 页` : ''
  if (hit.id?.kind === 'header') return prefix + '谱头'
  if (hit.id?.kind !== 'system') return prefix || '谱面'
  let location = prefix + `第 ${line} 行`
  const { courtesyTime } = hit.data ?? {}
  let { firstBar, lastBar } = hit.data ?? {}
  if (!firstBar) {
    for (const h of hits) {
      if (h.up !== index || h.id?.kind !== 'barline' || h.id.measure === undefined) continue
      const bar = h.id.measure + 1
      firstBar = Math.min(firstBar ?? bar, bar)
      lastBar = Math.max(lastBar ?? bar, bar)
    }
  }
  if (firstBar && lastBar) {
    const range = firstBar === lastBar ? firstBar : `${firstBar}–${lastBar}`
    location += `（第 ${range} 小节）`
  }
  if (courtesyTime && hits.some(h => h.up === index && h.hdr === 'signature' && h.ink?.[2] === right)) {
    location += '行末预告拍号'
  }
  return location
}
