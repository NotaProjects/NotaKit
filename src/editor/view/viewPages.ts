import { computed, nextTick, onMounted, onScopeDispose, readonly, ref, watch, type Ref } from 'vue'

// 页码从 1 起算。用引擎的实际分页位置和当前屏幕比例，缩放不改变文档。
export function useViewPages(area: Ref<HTMLElement | undefined>, screen: Ref<HTMLElement | undefined>, scrollPastEnds: () => boolean) {
  const current = ref(0)
  const count = ref(0)
  let offsets: number[] = []
  let columns = 1
  let gap = 0
  let spread = false
  // 双页能完整并排显示时按组翻页，放大后按单页翻动。
  const paired = ref(false)
  const range = computed(() => {
    const first = paired.value ? current.value - (current.value - 1) % 2 : current.value
    return { first, last: paired.value ? Math.min(first + 1, count.value) : first }
  })
  let space = 0
  function resize() {
    const host = area.value, sheet = screen.value
    if (!host || !sheet) return
    // 首尾各留半个视口，工作台改变高度时保持纸张的相对位置。
    const next = scrollPastEnds() ? Math.round(host.clientHeight / 2) : 0
    if (next !== space) {
      const top = host.scrollTop
      host.style.overflowAnchor = next ? 'none' : ''
      sheet.style.marginBlock = next ? next + 'px' : ''
      host.scrollTop = top + next - space
      space = next
    }
    measure()
  }
  watch(scrollPastEnds, resize, { flush: 'post' })
  function geometry() {
    const host = area.value
    const svg = screen.value?.querySelector('svg')
    if (!host || !svg || !offsets.length) return
    const bounds = svg.getBoundingClientRect()
    const box = svg.viewBox.baseVal
    const viewport = host.getBoundingClientRect()
    const top = bounds.top - viewport.top
    const left = bounds.left - viewport.left
    const scale = bounds.height / box.height
    const rows = Math.ceil(offsets.length / columns)
    const gutter = gap * scale
    const strideX = (bounds.width + gutter) / columns
    const strideY = (bounds.height + gutter) / rows
    return { host, svg, top, left, scale, y: box.y, rows, strideX, strideY, width: strideX - gutter, height: strideY - gutter }
  }
  function measure() {
    if (count.value <= 1) {
      paired.value = false
      current.value = count.value
      return
    }
    const g = geometry()
    if (!g || !g.scale) return
    // 只裁减编辑器的屏幕图形，点击层仍可聚焦、测量和滚到选区。四周多画四分之一视口。
    // 用各页排版尺寸计算可见性，不逐页读取 DOM 边界。滚动、翻页与缩放共用这次测量。
    const { host, svg, left, top, strideX, strideY } = g
    const width = host.clientWidth, height = host.clientHeight
    const pages = svg.firstElementChild?.children
    if (width && height && host.classList.contains('nk-canvas') && pages?.length === offsets.length) {
      for (let i = 0; i < pages.length; i++) {
        const x = left + (i % columns) * strideX
        const y = top + Math.floor(i / columns) * strideY
        const outside = x + g.width < -width / 4 || x > width * 1.25 ||
          y + g.height < -height / 4 || y > height * 1.25
        pages[i].toggleAttribute('data-offscreen', outside)
      }
    }
    paired.value = spread && g.left >= -1 && g.left + g.strideX + g.width <= g.host.clientWidth + 1
    if (columns > 1) {
      // 同时看得到多页时，保留点选或跳转到的那一页。
      function visible(offset: number, size: number, stride: number, viewport: number, index: number, total: number) {
        const start = offset + index * stride
        if (start >= -1 && start + size <= viewport + 1) return index
        return Math.min(total - 1, Math.max(0, Math.floor((viewport / 2 - offset) / stride)))
      }
      const active = Math.max(0, current.value - 1)
      const row = visible(g.top, g.height, g.strideY, g.host.clientHeight, Math.floor(active / columns), g.rows)
      const column = visible(g.left, g.width, g.strideX, g.host.clientWidth, active % columns, columns)
      current.value = Math.min(count.value, row * columns + column + 1)
      return
    }
    const center = (g.host.clientHeight / 2 - g.top) / g.scale + g.y
    const next = offsets.findIndex(y => y > center)
    current.value = next < 0 ? count.value : Math.max(1, next)
  }
  function update(starts: number[] = [], across = 1, spacing = 0, double = false) {
    const restore = across !== columns && count.value === starts.length ? current.value : 0
    columns = across
    gap = spacing
    spread = double
    offsets = starts
    count.value = offsets.length
    if (restore) nextTick(() => goToPage(restore))
    else measure()
  }
  function goToPage(page: number) {
    const g = geometry()
    if (!g || !Number.isInteger(page) || page < 1 || page > offsets.length) return false
    const row = Math.floor((page - 1) / columns)
    const top = (offsets[page - 1] - g.y) * g.scale
    g.host.scrollTop = row === 0 ? space : g.host.scrollTop + g.top + top
    if (page === 1) {
      // 初次挂载时纸张还未适配容器宽度，按临时宽度居中会截去第一页的左半边。
      g.host.scrollLeft = 0
    } else if (columns > 1) {
      const center = ((page - 1) % columns) * g.strideX + g.width / 2
      g.host.scrollLeft += g.left + center - g.host.clientWidth / 2
    }
    current.value = page
    measure()
    return true
  }
  // 横排先翻到目标页，再在页内跟随选区或播放光标。仅滚动到光标会让下一页停在视口边缘。
  function revealPage(target: Element) {
    if (columns === 1) return
    const box = target.getBoundingClientRect()
    const page = pageAt(box.left + box.width / 2, box.top + box.height / 2)
    if (page && page !== current.value) goToPage(page)
  }
  function followPlayhead(line: HTMLElement) {
    revealPage(line)
    const g = geometry()
    if (!g || !g.scale) return
    const width = g.host.clientWidth
    if (!width || g.width <= width) return
    const bounds = line.getBoundingClientRect()
    const x = bounds.left + bounds.width / 2 - g.host.getBoundingClientRect().left
    const col = Math.floor((x - g.left) / g.strideX)
    if (col < 0 || col >= columns) return
    // 读谱时给后续音符留出视野，接近边缘再移动。
    const left = g.left + col * g.strideX
    const right = left + g.width - width
    const move = x < width * .15 || x > width * .8 ? x - width / 3 : 0
    const delta = Math.max(left, Math.min(right, move))
    if (Math.abs(delta) >= 1) g.host.scrollLeft += delta
  }
  function revealSelection() {
    const target = screen.value?.querySelector('.caret') ?? screen.value?.querySelector('rect.selected')
    const host = area.value
    if (!target || !host) return false
    // 横排时相邻页可能已露出一部分。可见的选区只更新当前页，保留手动平移的位置。
    const box = target.getBoundingClientRect()
    const viewport = host.getBoundingClientRect()
    if (box.left >= viewport.left && box.right <= viewport.left + host.clientWidth
      && box.top >= viewport.top && box.bottom <= viewport.top + host.clientHeight) {
      if (columns > 1) current.value = pageAt(box.left + box.width / 2, box.top + box.height / 2) ?? current.value
      return true
    }
    revealPage(target)
    target.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    return true
  }
  function pageAt(x: number, y: number) {
    const g = geometry()
    if (!g || !g.scale) return
    const rect = g.host.getBoundingClientRect()
    const dx = x - rect.left - g.left, dy = y - rect.top - g.top
    const column = Math.floor(dx / g.strideX)
    const row = Math.floor(dy / g.strideY)
    if (dx % g.strideX >= g.width || dy % g.strideY >= g.height) return
    const page = row * columns + column + 1
    if (column >= 0 && column < columns && page > 0 && page <= count.value) return page
  }
  function pickPage(event: PointerEvent) {
    if (columns === 1) return
    const page = pageAt(event.clientX, event.clientY)
    if (page) current.value = page
  }
  let observer: ResizeObserver | undefined
  onMounted(() => {
    const host = area.value
    if (!host || !screen.value) return
    host.addEventListener('scroll', measure)
    host.addEventListener('pointerdown', pickPage, true)
    observer = new ResizeObserver(resize)
    observer.observe(host)
    observer.observe(screen.value)
  })
  onScopeDispose(() => {
    area.value?.removeEventListener('scroll', measure)
    area.value?.removeEventListener('pointerdown', pickPage, true)
    observer?.disconnect()
  })
  return { range, current: readonly(current), count: readonly(count), update, goToPage, revealSelection, followPlayhead }
}
