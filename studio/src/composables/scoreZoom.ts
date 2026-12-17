import { onMounted, onScopeDispose, type ShallowRef } from 'vue'
import type { NotaEditorInstance, NotaView } from '@notakit/vue'

type Gesture = MouseEvent & { scale: number }

export function useScoreZoom(view: ShallowRef<InstanceType<typeof NotaView> | undefined>, editor: NotaEditorInstance) {
  const events = new AbortController()
  let initial = 0
  let frame = 0
  let percent = 100
  function zoom(value: number, event: MouseEvent) {
    percent = Math.min(300, Math.max(40, value))
    cancelAnimationFrame(frame)
    frame = requestAnimationFrame(() => {
      frame = 0
      void view.value?.zoomAt(Math.round(percent), event.clientX, event.clientY)
    })
  }
  // Chromium 将触控板捏合送成 Ctrl + wheel，WebKit 则给出整段手势的累计倍率。
  function wheel(event: WheelEvent) {
    if (!event.ctrlKey) return
    event.preventDefault()
    if (initial || document.querySelector('dialog[open]')) return
    const delta = event.deltaY * (event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? innerHeight : 1)
    zoom((frame ? percent : editor.state.zoom) * Math.exp(-delta * 0.005), event)
  }
  function gesture(event: Event) {
    event.preventDefault()
    if (event.type === 'gestureend') { initial = 0; return }
    if (document.querySelector('dialog[open]')) return
    if (event.type === 'gesturestart') initial = editor.state.zoom
    else if (initial) zoom(initial * (event as Gesture).scale, event as Gesture)
  }
  onMounted(() => {
    const options = { passive: false, capture: true, signal: events.signal }
    window.addEventListener('wheel', wheel, options)
    for (const name of ['gesturestart', 'gesturechange', 'gestureend']) window.addEventListener(name, gesture, options)
  })
  onScopeDispose(() => { events.abort(); cancelAnimationFrame(frame) })
}
