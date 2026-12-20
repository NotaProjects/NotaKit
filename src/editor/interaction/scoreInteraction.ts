import { computed, onScopeDispose, ref, shallowRef, watch, watchEffect } from 'vue'
import type { Editor } from '../../core/edit'
import { value } from '../../core/snapshot'
import { layout, PagedLayout, type View } from '../../engine/layout'
import { pageGap } from '../view/pageArrangement'
import { element } from '../../engine/svg'
import type { InteractionContext } from '../useNotaEditor'
import type { ViewHost } from '../view/viewHost'
import { emptyCaret, mapNotes, type Target } from './geometry'
import type { ToolPage } from '../controls/toolbar/toolPage'
import { activeVoice } from '../voices/voices'
import { voiceActions } from '../voices/voiceActions'
import { inlineLyrics } from './inlineLyrics'
import { bindText } from '../commands/text'
import { PageLayers } from './pageLayers'
import { annotationIndex, bindAnnotations } from '../commands/annotations'
import { bindBarlines } from '../commands/barlines'
import { bindSignatures } from '../commands/signatures'
import { bindPointer } from './pointer'
import { selectionDrag } from './selectionDrag'
import { usePitchDrag } from './pitchDrag'
import { useBeatIssues } from '../view/beatIssues'
import { keydown } from '../keyboard/keyboard'

export function attachScore(host: ViewHost, editor: Editor, ctx: InteractionContext, signal: AbortSignal) {
  const { area, screen } = host
  const { page, numeric } = ctx
  const view = computed<View>(() => host.mode === 'jianpu' ? 'original' : host.mode ?? ctx.view.value)
  const width = computed(() => host.width ?? ctx.width.value)
  const zoom = computed(() => host.zoom ?? ctx.zoom.value)
  const isNumeric = computed(() => view.value === 'original' || (view.value === 'mixed' && numeric.value))
  const picking = () => ctx.panels.picking
  const barline = computed(() => {
    const p = page.value
    return p?.kind === 'barline' ? (p.before ? 'before' : 'after') + p.at : undefined
  })
  const open = (tool: ToolPage) => {
    if (host.requestTool) host.requestTool(tool)
    else ctx.panels.open(tool)
  }
  const drag = usePitchDrag(editor)
  const layers = new PageLayers()
  let pages: PagedLayout | undefined
  function discardPages() {
    layers.clear()
    pages?.engine.free()
    pages = undefined
  }
  onScopeDispose(discardPages)
  watch([() => editor.state.lane, () => host.pageArrangement, () => host.showBreaks], discardPages)
  const voiceMenu = voiceActions(host, editor, ctx.api)
  const { notice, update, jump } = useBeatIssues(editor)
  const scene = shallowRef<{ svg: SVGSVGElement; targets: Target[]; scale: number; across: number; start?: { x: number; y: number } }>()
  const lyrics = inlineLyrics(host, editor, ctx, () => scene.value?.targets ?? [], signal)
  const available = ref(Infinity)
  const resize = new ResizeObserver(([entry]) => { available.value = entry.contentRect.width })
  resize.observe(area)
  onScopeDispose(() => resize.disconnect())
  watch([view, width, zoom, available, ctx.error, () => host.pageArrangement], drag.cancel)
  watchEffect(() => {
    if (notice.value) area.setAttribute('aria-description', notice.value)
    else area.removeAttribute('aria-description')
    if (screen.dataset.view !== view.value) screen.dataset.view = view.value
    screen.classList.toggle('zoomed', zoom.value > 100)
    screen.classList.toggle('entering', !!editor.state.entering && !!editor.state.pencil && !picking() && view.value !== 'original')
  })

  const continuation = computed(() => {
    if (!editor.state.entering || picking() || (view.value !== 'staff' && view.value !== 'mixed')) return
    const { timeline, snapshot } = editor.score
    const last = timeline.bars.at(-1)
    const anchor = timeline.items[editor.cursor - 1]
    if (!last || !anchor || editor.state.group || (editor.state.measure && !editor.note)) return
    if (last.items.filter(t => t.voice === anchor.voice).at(-1)?.index !== anchor.index) return
    const capacity = value(snapshot.timing.capacities[last.id])
    if (capacity && value(snapshot.timing.totals[last.id]?.[anchor.voice]) === capacity) return anchor
  })

  function draw() {
    // 切换谱式、布局或文档时，旧命中区域上的临时拖动一并结束。
    drag.cancel()
    try {
      const options = { width: width.value, layoutOptions: host.layoutOptions }
      const tail = continuation.value
      // 临时小节只参与屏幕排版。一次替换谱面，避免中间布局改变视口。
      const placeholder = lyrics.preview()
      // 缓存随可编辑视图释放。连续排版和临时录入层不能共用已提交的分页。
      if (!tail && !placeholder &&
        editor.score.snapshot.score.print.paper && options.layoutOptions?.pagination !== 'continuous') {
        pages ??= new PagedLayout()
      } else discardPages()
      const scoreLayout = layout(editor.session, editor.score, view.value, options, undefined, pages)
      const fragment = placeholder ? layout(editor.session, editor.score, view.value, options, placeholder) : tail ? layout(editor.session, editor.score, view.value, options, {
        type: 'continueMeasure', voice: tail.voice,
      }) : scoreLayout
      const svg = host.present(fragment, scoreLayout)
      if (view.value === 'staff' || view.value === 'mixed') screen.append(drag.layer)
      const annotations = annotationIndex(editor)
      const notes = layers.update(svg, fragment, (layer, part) => {
        const mapped = mapNotes(layer, part.hits, view.value)
        bindBarlines(layer, part, tool => {
          editor.select(-1)
          open(tool)
        }, editor.state.lane, host.showBreaks ? bar => {
          ctx.api.selectBreak(bar)
          host.focus()
        } : undefined)
        bindSignatures(layer, part, open)
        bindAnnotations(layer.svg, part, editor, annotations, open, !!ctx.api.onEditText)
        bindText(layer, part, editor, view.value, lyrics.go, ctx.api.onEditText)
        return mapped
      })
      const { targets, issues } = activeVoice(fragment, notes, editor.state.lane)
      if (tail) {
        const measures = new Set(fragment.timeline.bars.map(bar => bar.id))
        for (let i = targets.length - 1; i >= 0; i--) {
          const target = targets[i]
          if (target.measure ? measures.has(target.measure) : editor.score.timeline.byId.has(target.id)) continue
          // 其他声部的预览休止只参与显示，还没有正式事件 ID。
          if (!target.measure || target.voice !== tail.voice) {
            delete target.group.dataset.note
            target.box.remove()
            targets.splice(i, 1)
            continue
          }
          delete target.box.dataset.measure
          // 临时小节 ID 不属于编辑会话。以真实末音为锚点，让首音和新小节一起撤销。
          target.continuation = tail.index
          target.box.setAttribute('aria-label', '下一小节')
        }
      }
      bindPointer(svg, editor, view.value, fragment.hits, targets, value => { numeric.value = value }, drag, picking, signal, voiceMenu)
      lyrics.locate(svg)
      const emptyStart = editor.emptyStart
      svg.classList.toggle('empty-start', emptyStart)
      update(svg, targets, emptyStart ? [] : issues)
      // 横排时适合单页宽度，双页时适合整组宽度。
      const columns = svg.dataset.paper && host.pageArrangement === 'horizontal' ? fragment.pages?.length || 1 : 1
      const total = svg.viewBox.baseVal.width
      const across = columns > 1 ? columns * total / (total - (columns - 1) * pageGap(fragment.ptPerUnit)) : 1
      const start = targets.length && !emptyStart ? undefined : emptyCaret(fragment.hits, fragment.ptPerUnit, view.value)
      scene.value = { svg, targets, scale: fragment.ptPerUnit, across, start }
    } catch (e) {
      discardPages()
      scene.value = undefined
      console.error('乐谱排版失败', e)
      host.clear('排版失败，可撤销后再试。', draw)
    }
  }
  // 单独监听乐谱引用。仅选区变化时保持现有 SVG 和指针捕获。
  // 通过 getter 读取 shallowRef，避免普通选音也强制重绘并中断拖音。
  watch([() => lyrics.current.value, continuation, () => editor.score, () => editor.state.lane, view, width,
    () => host.layoutOptions, () => host.showBreaks, () => host.pageArrangement], draw, { immediate: true })

  // 谱行可能沿用旧节点，也可能只重建点击区。按节点差集更新样式，避免每次改音写整谱。
  let selectedNodes = new Set<Element>()
  let activeLines = new Set<Element>()
  let activeBreaks = new Set<Element>()
  function highlight(previous: Set<Element>, next: Set<Element>, name: string) {
    for (const node of previous) if (!next.has(node)) node.classList.remove(name)
    for (const node of next) if (!previous.has(node)) node.classList.add(name)
    return next
  }
  watchEffect(() => {
    if (!scene.value) {
      selectedNodes.clear()
      activeLines.clear()
      activeBreaks.clear()
      return
    }
    const { svg, scale, targets, across, start } = scene.value
    const box = svg.viewBox.baseVal
    const base = Math.min(box.width * scale * 2.55, available.value * across)
    svg.style.width = base * zoom.value / 100 + 'px'
    svg.style.height = 'auto'
    const note = editor.note
    const { measure, voice } = editor.state
    const active = note?.id ?? measure
    const selected = new Set(editor.selection.indices.map(i => editor.score.notes[i].id))
    const nodes = new Set<Element>()
    for (const n of targets) {
      if (selected.has(n.id) || n.shared?.some(id => selected.has(id))) {
        nodes.add(n.box)
        nodes.add(n.group)
      } else if (n.measure && !note && n.id === measure && n.voice === voice) nodes.add(n.box)
    }
    selectedNodes = highlight(selectedNodes, nodes, 'selected')
    const line = barline.value
    const lines = new Set(line ? svg.querySelectorAll(`[data-line="${line}"]`) : [])
    activeLines = highlight(activeLines, lines, 'line-active')
    const bar = ctx.api.state.selectedBreak
    const marks = new Set(bar == null ? [] : svg.querySelectorAll(`[data-break-after="${bar}"]`))
    for (const mark of activeBreaks) if (!marks.has(mark)) mark.setAttribute('aria-pressed', 'false')
    for (const mark of marks) if (!activeBreaks.has(mark)) mark.setAttribute('aria-pressed', 'true')
    activeBreaks = marks
    for (const overlay of Array.from(svg.children)) {
      if (overlay.matches('.caret, .note-preview')) overlay.remove()
    }
    if (!editor.state.entering) return
    const caret = targets.find(n => n.continuation !== undefined && !n.numeric)
      ?? targets.find(n => (n.id === active || (active && n.shared?.includes(active))) && n.numeric === isNumeric.value)
      ?? targets.filter(n => n.numeric === isNumeric.value).at(-1)
    const position = start ?? (caret && { x: caret.x + 7 / scale, y: caret.y })
    if (!position || position.y > box.y + box.height) return
    const { x, y } = position
    svg.append(element('line', {
      x1: x, x2: x, y1: y - 12 / scale, y2: y + 12 / scale,
      class: 'caret', 'stroke-width': 1 / scale, 'pointer-events': 'none',
    }))
  })

  function startSelection(event: PointerEvent) {
    if ((event.target as Element).closest('button')) return
    host.focus()
    if (barline.value) ctx.closeTools()
    if (event.target !== area || event.button !== 0 || !event.isPrimary || !scene.value || editor.state.entering) return
    if (!picking()) editor.select(-1)
    selectionDrag(event, scene.value.svg, editor, scene.value.targets, signal)
  }
  function handleKey(event: KeyboardEvent) {
    if (event.target !== area || event.defaultPrevented) return
    if (!event.isComposing && (event.key === 'F2' || ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === 'l'))) {
      event.preventDefault()
      lyrics.start()
    } else if (!event.isComposing && event.key === 'F8' && notice.value) {
      event.preventDefault()
      jump(event.shiftKey)
    } else keydown(event, ctx.api, isNumeric.value)
  }
  area.addEventListener('pointerdown', startSelection, { signal })
  area.addEventListener('keydown', handleKey, { signal })
}
