import { inject, onBeforeUnmount, type InjectionKey, type Ref } from 'vue'
import { positionHint } from './hints'

export const ownsView: InjectionKey<(target: Node) => boolean> = Symbol('ownsView')

export function useToolHint(control: Ref<HTMLElement | undefined>, tip: Ref<HTMLElement | undefined>, disabled: () => boolean) {
  const inView = inject(ownsView, undefined)
  let touch: Touch | undefined
  let timer: ReturnType<typeof setTimeout>
  let suppressTap = false
  let ignoreHoverUntil = 0
  let dismiss: AbortController | undefined

  function close() {
    clearTimeout(timer)
    tip.value?.hidePopover?.()
  }

  function start(event: TouchEvent) {
    close()
    touch = event.touches[0]
    suppressTap = false
    if (event.touches.length !== 1) return cancel()
    timer = setTimeout(() => {
      suppressTap = true
      tip.value?.showPopover?.()
    }, 480)
  }

  function move(event: TouchEvent) {
    if (!touch) return
    const p = event.touches[0]
    if (!p || Math.hypot(p.clientX - touch.clientX, p.clientY - touch.clientY) > 10) cancel()
  }

  function cancel() {
    suppressTap = true
    touch = undefined
    ignoreHoverUntil = performance.now() + 500
    close()
  }

  function release(event: TouchEvent) {
    touch = undefined
    ignoreHoverUntil = performance.now() + 500
    clearTimeout(timer)
    // 部分浏览器在长按松手后仍会合成一次点击，不能让它执行删除等命令。
    if (!suppressTap) return
    if (event.cancelable) event.preventDefault()
    timer = setTimeout(close, 2000)
  }

  function activate(event: MouseEvent) {
    if (disabled() || (suppressTap && event.detail > 0)) {
      event.preventDefault()
      event.stopPropagation()
      return
    }
    close()
    return true
  }

  function onInterest(event: Event) {
    if (touch || performance.now() < ignoreHoverUntil) event.preventDefault()
  }

  function toggle(event: Event) {
    dismiss?.abort()
    if ((event as ToggleEvent).newState !== 'open' || !tip.value || !control.value) return
    positionHint(control.value, tip.value)
    dismiss = new AbortController()
    const options = { capture: true, signal: dismiss.signal }
    window.addEventListener('scroll', close, options)
    window.addEventListener('resize', close, options)
    window.addEventListener('pointerdown', e => {
      if (!tip.value?.contains(e.target as Node)) close()
    }, options)
    window.addEventListener('keydown', e => {
      if (e.key !== 'Escape' || e.isComposing) return
      // 先收起提示，同一次 Esc 不应让谱面退出录入或取消选区。
      if (inView?.(e.target as Node) || control.value?.closest('.nk-editor')?.contains(e.target as Node)) e.preventDefault()
      close()
    }, options)
  }

  onBeforeUnmount(() => {
    clearTimeout(timer)
    dismiss?.abort()
  })
  return {
    start, move, cancel, release, activate, onInterest, toggle,
    press() { suppressTap = false; close() },
    context(event: MouseEvent) { if (touch) event.preventDefault() },
  }
}
