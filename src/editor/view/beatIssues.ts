// 改自 Dolce 的 beatcheck.ts 与 visual/beatnav.ts，按音符 ID 连接同一小节的两层谱。
import { computed, nextTick, ref, shallowRef } from 'vue'
import { quarter } from '../../core/score'
import type { Editor } from '../../core/edit'
import type { BeatIssue } from '../../engine/layout'
import { element } from '../../engine/svg'
import type { Target } from '../interaction/geometry'

function beatText(value: number) {
  const whole = Math.floor(value)
  const part = value - whole
  if (!part) return String(whole)
  const d = [2, 4, 8, 16, 32].find(n => Number.isInteger(part * n))
  if (!d) return String(+value.toFixed(3))
  return (whole ? whole + ' ' : '') + (part * d) + '/' + d
}

function describe(issue: BeatIssue) {
  const gap = issue.want - issue.got
  return '第 ' + (issue.measureIndex + 1) + ' 小节' + (gap > 0 ? '缺 ' : '多 ') + beatText(Math.abs(gap)) + ' 拍'
}

// 按从长到短的时值分解差额，优先使用附点。
function durationMark(beats: number, unit = 4) {
  const glyphs = ['\uE1DF', '\uE1DD', '\uE1DB', '\uE1D9', '\uE1D7', '\uE1D5', '\uE1D3', '\uE1D2']
  let left = Math.round(Math.abs(beats) * quarter * 4 / unit)
  let mark = ''
  for (let i = glyphs.length - 1; i >= 0; i--) {
    const length = 2 ** i
    while (left >= length) {
      mark += glyphs[i]
      left -= length
      if (i && left >= length / 2) {
        mark += '\uE1E7'
        left -= length / 2
      }
    }
  }
  return mark
}

function highlight(svg: SVGSVGElement, targets: Target[], issue: BeatIssue, occupied: DOMRect[]) {
  const ids = new Set(issue.ids)
  const rows = new Map<string, DOMRect[]>()
  for (const target of targets) {
    if ((target.measure && target.voice!==issue.voice)||!ids.has(target.id)) continue
    const row = target.system + '/' + (target.staffTop ?? 'number')
    if (!rows.has(row)) rows.set(row, [])
    rows.get(row)!.push(target.box.getBBox())
  }
  let top: SVGRectElement | undefined
  for (const boxes of rows.values()) {
    const x = Math.min(...boxes.map(b => b.x))
    const y = Math.min(...boxes.map(b => b.y))
    const rect = element('rect', {
      x, y, width: Math.max(...boxes.map(b => b.x + b.width)) - x,
      height: Math.max(...boxes.map(b => b.y + b.height)) - y,
      rx: 3, class: 'beat-issue', 'pointer-events': 'none', 'aria-hidden': 'true',
    })
    svg.prepend(rect)
    if (!top || y < top.y.baseVal.value) top = rect
  }
  if (!top) return
  const bounds = top.getBBox()
  const size = targets.some(t => !t.numeric) ? 16 : 9
  const mark = element('text', {
    'font-size': size, class: 'beat-delta',
    'pointer-events': 'none', 'aria-hidden': 'true',
  })
  const sign = element('tspan', { 'font-family': 'sans-serif', 'font-weight': 700 })
  sign.textContent = issue.want > issue.got ? '−' : '+'
  const notes = element('tspan', { 'font-family': 'Bravura', dx: size * .12 })
  notes.textContent = durationMark(issue.want - issue.got,issue.unit)
  mark.append(sign, notes)
  svg.append(mark)

  // 在固定 viewBox 上定位，不改变谱表行距。Bravura 的字体行框比音符墨迹高得多。
  const width = mark.getComputedTextLength()
  const height = size * 1.35
  const gap = size * .12
  const view = svg.viewBox.baseVal
  const right = bounds.x + bounds.width
  const above = bounds.y - height
  const limit = view.x + view.width - width
  const x = Math.max(view.x, Math.min(right - width * .65, limit))
  const candidates = [
    [x, above],
    [right + gap, above],
    [right + width * .65, above],
    [right + gap, bounds.y - height * .35],
    [right + gap, bounds.y],
    [x, above + gap],
  ]
  // 相邻小节过密时沿红框上沿向左找空位。
  for (let left = x - size; left >= bounds.x; left -= size) candidates.push([left, above])
  const [left, topY] = candidates.find(([l, t]) =>
    l >= view.x && l <= limit && t >= view.y && t + height <= view.y + view.height &&
    !occupied.some(b => l < b.right && l + width > b.left && t < b.bottom && t + height > b.top)
  ) ?? [x, above]
  occupied.push(new DOMRect(left, topY, width, height))
  mark.setAttribute('x', String(left))
  mark.setAttribute('y', String(topY + size * 1.04))
}

export function useBeatIssues(editor: Editor) {
  const issues = shallowRef<BeatIssue[]>([])
  const cursor = ref(-1)
  let targets: Target[] = []
  const notice = computed(() => {
    const list = issues.value
    if (!list.length) return ''
    const i = Math.max(0, cursor.value)
    return describe(list[i]) + (list.length > 1 ? ' · ' + (i + 1) + '/' + list.length : '')
  })

  function update(svg: SVGSVGElement, notes: Target[], list: BeatIssue[]) {
    targets = notes
    issues.value = list
    cursor.value = -1
    if (!list.length) return
    const occupied = notes.map(note => DOMRect.fromRect(note.box.getBBox()))
    // 歌词、连音线、谱头和小节线可能在音符命中框之外，统一换算到谱面坐标。
    const inverse = svg.getScreenCTM()!.inverse()
    for (const shape of svg.querySelectorAll('text, path, line')) {
      if (shape.closest('[data-note]')) continue
      const box = shape.getBoundingClientRect()
      if (!box.height) continue
      const p = new DOMPoint(box.left, box.top).matrixTransform(inverse)
      occupied.push(new DOMRect(p.x, p.y, box.width * inverse.a, box.height * inverse.d))
    }
    for (const issue of list) highlight(svg, notes, issue, occupied)
  }

  function jump(back: boolean) {
    const count = issues.value.length
    if (!count) return
    const previous = cursor.value < 0 && back ? 0 : cursor.value
    cursor.value = (previous + (back ? -1 : 1) + count) % count
    const first = issues.value[cursor.value].ids[0]
    const lane=targets.find(t=>t.id===first && t.measure && t.voice===issues.value[cursor.value].voice)
    if(lane)editor.selectMeasure(lane.id,lane.voice)
    else editor.select(editor.score.notes.findIndex(n => n.id === first))
    nextTick(() => targets.find(t => t.id === first)?.box.scrollIntoView({ block: 'nearest', inline: 'nearest' }))
  }

  return { notice, update, jump }
}
