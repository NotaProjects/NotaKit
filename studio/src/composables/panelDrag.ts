import { watch, type Ref } from 'vue'

// 面板未拖动时跟随各自的初始位置，拖动后只在内容或视口变化时修正边界。
export function usePanelDrag(panel: Readonly<Ref<HTMLElement | undefined>>, align?: () => void) {
  let moved = false
  let grabX = 0, grabY = 0
  function place(left: number, top: number) {
    const el = panel.value!
    el.style.left = Math.max(6, Math.min(left, innerWidth - el.offsetWidth - 6)) + 'px'
    el.style.top = Math.max(6, Math.min(top, innerHeight - el.offsetHeight - 6)) + 'px'
  }
  function grab(e: PointerEvent) {
    if (!e.isPrimary || e.button !== 0) return
    e.preventDefault()
    const box = panel.value!.getBoundingClientRect()
    grabX = e.clientX - box.left
    grabY = e.clientY - box.top
    ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
  }
  function drag(e: PointerEvent) {
    if (!(e.currentTarget as HTMLElement).hasPointerCapture(e.pointerId)) return
    moved = true
    place(e.clientX - grabX, e.clientY - grabY)
  }
  function nudge(e: KeyboardEvent) {
    const step = e.shiftKey ? 40 : 10
    const dx = e.key === 'ArrowRight' ? step : e.key === 'ArrowLeft' ? -step : 0
    const dy = e.key === 'ArrowDown' ? step : e.key === 'ArrowUp' ? -step : 0
    if (!dx && !dy) return
    e.preventDefault()
    moved = true
    const el = panel.value!
    place(el.offsetLeft + dx, el.offsetTop + dy)
  }

  watch(panel, (el, _, cleanup) => {
    if (!el) return
    function adjust() {
      if (!el?.offsetWidth) return
      if (!moved) align?.()
      else place(el.offsetLeft, el.offsetTop)
    }
    const observer = new ResizeObserver(adjust)
    observer.observe(el)
    window.addEventListener('resize', adjust)
    cleanup(() => {
      observer.disconnect()
      window.removeEventListener('resize', adjust)
      if (moved || align) {
        el.style.left = ''
        el.style.top = ''
      }
      moved = false
    })
  }, { flush: 'post' })

  return { handle: { pointerdown: grab, pointermove: drag, keydown: nudge }, place, get moved() { return moved } }
}
