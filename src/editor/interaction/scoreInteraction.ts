import { computed, onScopeDispose, ref, shallowRef, watch, watchEffect } from 'vue'
import type { Editor } from '../../core/edit'
import { layout, type View } from '../../engine/layout'
import { pageGap } from '../view/pageArrangement'
import { element } from '../../engine/svg'
import type { InteractionContext } from '../useNotaEditor'
import type { ViewHost } from '../view/viewHost'
import { emptyCaret, mapNotes, type Target } from './geometry'
import type { ToolPage } from '../controls/toolbar/toolPage'
import { activeVoice } from '../voices/voices'
import { voiceActions } from '../voices/voiceActions'
import { bindAnnotations } from '../commands/annotations'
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
  const voiceMenu = voiceActions(host, editor, ctx.api)
  const { notice, update, jump } = useBeatIssues(editor)
  const scene = shallowRef<{ svg: SVGSVGElement; targets: Target[]; scale: number; across: number; start?: { x: number; y: number } }>()
  const available = ref(Infinity)
  const resize = new ResizeObserver(([entry]) => { available.value = entry.contentRect.width })
  resize.observe(area)
  onScopeDispose(() => resize.disconnect())
  watch([view, width, zoom, available, ctx.error, () => host.pageArrangement], drag.cancel)
  watchEffect(() => {
    if (notice.value) area.setAttribute('aria-description', notice.value)
    else area.removeAttribute('aria-description')
    screen.dataset.view = view.value
    screen.classList.toggle('zoomed', zoom.value > 100)
    screen.classList.toggle('entering', !!editor.state.entering && !!editor.state.pencil && !picking() && view.value !== 'original')
  })

  function draw() {
    try {
      const preview = drag.preview.value
      const fragment = layout(editor.session, editor.score, view.value, {
        width: width.value, layoutOptions: host.layoutOptions,
      }, preview)
      const svg = host.present(fragment, !!preview)
      const { targets, issues } = activeVoice(fragment, mapNotes(svg, fragment.hits, view.value), editor.state.lane)
      bindBarlines(svg, fragment, tool => {
        editor.select(-1)
        open(tool)
      }, editor.state.lane, host.showBreaks ? bar => {
        ctx.api.selectBreak(bar)
        host.focus()
      } : undefined)
      drag.align(svg, targets, fragment.hits)
      bindPointer(svg, editor, view.value, fragment.hits, targets, value => { numeric.value = value }, drag, picking, signal, voiceMenu)
      bindSignatures(svg, fragment, open)
      bindAnnotations(svg, fragment, editor, open)
      update(svg, targets, issues)
      // 横排时适合单页宽度，双页时适合整组宽度。
      const columns = svg.dataset.paper && host.pageArrangement === 'horizontal' ? fragment.pages?.length || 1 : 1
      const total = svg.viewBox.baseVal.width
      const across = columns > 1 ? columns * total / (total - (columns - 1) * pageGap(fragment.ptPerUnit)) : 1
      const start = targets.length ? undefined : emptyCaret(fragment.hits, fragment.ptPerUnit, view.value)
      scene.value = { svg, targets, scale: fragment.ptPerUnit, across, start }
    } catch (e) {
      drag.cancel()
      scene.value = undefined
      console.error('乐谱排版失败', e)
      host.clear('排版失败，可撤销后再试。', draw)
    }
  }
  // 单独监听乐谱引用。仅选区变化时保持现有 SVG 和指针捕获。
  watch([() => drag.preview.value, () => editor.score, () => editor.state.lane, view, width,
    () => host.layoutOptions, () => host.showBreaks, () => host.pageArrangement], draw, { immediate: true })

  watchEffect(() => {
    if (!scene.value) return
    const { svg, scale, targets, across, start } = scene.value
    const box = svg.viewBox.baseVal
    const base = Math.min(box.width * scale * 2.55, available.value * across)
    svg.style.width = base * zoom.value / 100 + 'px'
    svg.style.height = 'auto'
    const active = editor.note?.id ?? editor.state.measure
    const selected = new Set(editor.selection.indices.map(i=>editor.score.notes[i].id))
    for (const n of targets) {
      const empty = n.measure && !editor.note && n.id===editor.state.measure && n.voice===editor.state.voice
      const picked = selected.has(n.id) || !!n.shared?.some(id => selected.has(id))
      n.box.classList.toggle('selected', !!empty || picked)
      n.group.classList.toggle('selected', picked)
    }
    for(const group of svg.querySelectorAll<SVGElement>('[data-line]')){
      group.classList.toggle('line-active',group.dataset.line===barline.value)
    }
    for (const mark of svg.querySelectorAll<SVGElement>('[data-break-after]')) {
      mark.setAttribute('aria-pressed', String(Number(mark.dataset.breakAfter) === ctx.api.state.selectedBreak))
    }
    svg.querySelector('.caret')?.remove()
    svg.querySelector('.note-preview')?.remove()
    if (!editor.state.entering) return
    const caret = targets.find(n => (n.id === active || (active && n.shared?.includes(active))) && n.numeric === isNumeric.value)
      ?? targets.filter(n => n.numeric === isNumeric.value).at(-1)
    const position = caret ? { x: caret.x + 7 / scale, y: caret.y } : start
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
    if (!event.isComposing && event.key === 'F8' && notice.value) {
      event.preventDefault()
      jump(event.shiftKey)
    } else keydown(event, ctx.api, isNumeric.value)
  }
  area.addEventListener('pointerdown', startSelection, { signal })
  area.addEventListener('keydown', handleKey, { signal })
}
