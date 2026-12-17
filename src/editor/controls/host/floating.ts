import { nextTick, shallowRef, watchEffect, type CSSProperties, type Ref } from 'vue'

type ElementRef = Readonly<Ref<HTMLElement | undefined | null>>
export function useFloatingPanel(panel: ElementRef, home?: ElementRef, onDrag?: (x: number, y: number) => void) {
  const floating = shallowRef<CSSProperties>()

  function reset() {
    floating.value = undefined
    if (home?.value) home.value.style.height = ''
  }

  function place(x: number, y: number) {
    const el = panel.value!
    const box = el.getBoundingClientRect()
    if (!floating.value && home?.value) home.value.style.height = box.height + 'px'
    const viewport = window.visualViewport
    const left = viewport?.offsetLeft ?? 0
    const top = viewport?.offsetTop ?? 0
    const width = viewport?.width ?? document.documentElement.clientWidth
    const height = viewport?.height ?? document.documentElement.clientHeight
    const point = {
      position: 'fixed',
      maxWidth: width + 'px',
      maxHeight: height + 'px',
      left: Math.max(left, Math.min(x, left + width - box.width)) + 'px',
      top: Math.max(top, Math.min(y, top + height - box.height)) + 'px',
    } as const
    floating.value = point
    return point
  }

  watchEffect(cleanup => {
    const el = panel.value
    if (!el) return reset()
    const adjust = () => {
      if (!floating.value) return
      const box = el.getBoundingClientRect()
      place(box.left, box.top)
    }
    const resize = new ResizeObserver(adjust)
    resize.observe(el)
    const events = new AbortController()
    const options = { signal: events.signal }
    window.addEventListener('resize', adjust, options)
    window.visualViewport?.addEventListener('resize', adjust, options)
    window.visualViewport?.addEventListener('scroll', adjust, options)
    cleanup(() => {
      resize.disconnect()
      events.abort()
    })
  })

  function drag(x: number, y: number) {
    const point = place(x, y)
    onDrag?.(parseFloat(point.left), parseFloat(point.top))
  }

  const handle = panelHandle(panel, (box, dx, dy) => drag(box.left + dx, box.top + dy), home)
  return { floating, place, handle, reset }
}

export function panelHandle(panel: ElementRef, change: (box: DOMRect, dx: number, dy: number) => void, home?: ElementRef) {
  function pointerdown(e: PointerEvent) {
    if (!e.isPrimary || e.button !== 0) return
    const box = panel.value!.getBoundingClientRect()
    // 工具栏在拖动时切换 Teleport，由停靠位接管指针。独立浮窗直接用手柄捕获。
    const target = home?.value ?? (e.currentTarget as HTMLElement)
    target.setPointerCapture(e.pointerId)
    function move(event: PointerEvent) {
      if (event.pointerId !== e.pointerId) return
      change(box, event.clientX - e.clientX, event.clientY - e.clientY)
    }
    target.addEventListener('pointermove', move)
    target.addEventListener('lostpointercapture', () => target.removeEventListener('pointermove', move), { once: true })
  }

  function keydown(e: KeyboardEvent) {
    const step = e.shiftKey ? 40 : 10
    const dx = e.key === 'ArrowLeft' ? -step : e.key === 'ArrowRight' ? step : 0
    const dy = e.key === 'ArrowUp' ? -step : e.key === 'ArrowDown' ? step : 0
    if (!dx && !dy) return
    e.preventDefault()
    const button = e.currentTarget as HTMLElement
    const box = panel.value!.getBoundingClientRect()
    change(box, dx, dy)
    nextTick(() => button.focus({ preventScroll: true }))
  }

  return { pointerdown, keydown }
}
