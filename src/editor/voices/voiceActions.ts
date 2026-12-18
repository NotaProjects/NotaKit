import { onScopeDispose, watch } from 'vue'
import type { Editor } from '../../core/edit'
import type { NotaEditorInstance } from '../api'
import type { ViewHost } from '../view/viewHost'
import { voiceGroups } from './voiceGroups'

// 浮层只挂到可编辑视图，避免进入 SVG、打印和只读展示。
export function voiceActions(host: ViewHost, editor: Editor, api: NotaEditorInstance) {
  const badge = document.createElement('button')
  const label = document.createElement('span')
  badge.append(label)
  const menu = document.createElement('button')
  badge.type = menu.type = 'button'
  badge.className = 'nk-voice-lock'
  menu.className = 'nk-voice-menu'
  // 长按松手时会合成一次点击，自动关闭的 popover 会在用户操作前消失。
  menu.popover = 'manual'
  let events: AbortController | undefined
  function dismiss() {
    events?.abort()
    menu.remove()
  }
  function unlock() {
    editor.setLane('')
    host.focus()
  }
  badge.onclick = unlock
  watch([() => editor.state.lane, () => editor.score], ([lane]) => {
    dismiss()
    badge.remove()
    if (!lane) return
    const voice = voiceGroups(api).flatMap(group => group.buttons).find(item => item.key === lane)
    if (!voice) return
    label.textContent = voice.name
    badge.title = '解除锁定 · ' + voice.name
    badge.setAttribute('aria-label', badge.title)
    host.area.append(badge)
  }, { immediate: true })
  onScopeDispose(() => {
    dismiss()
    badge.remove()
  })

  return (index: number, x: number, y: number) => {
    const lane = editor.score.timeline.items[index]?.lane
    if (!lane || editor.score.timeline.voices.size < 2) return
    if (api.onNoteContextMenu) return api.onNoteContextMenu(index, x, y)
    const locked = !!editor.state.lane
    menu.textContent = locked ? '解除锁定' : '锁定此声部'
    menu.onclick = () => {
      dismiss()
      if (locked) unlock()
      else {
        editor.setLane(lane)
        editor.select(index)
        host.focus()
      }
    }
    dismiss()
    events = new AbortController()
    const options = { capture: true, signal: events.signal }
    document.addEventListener('pointerdown', event => {
      if (!event.composedPath().includes(menu)) dismiss()
    }, options)
    document.addEventListener('keydown', event => {
      if (event.key !== 'Escape' || event.isComposing) return
      event.preventDefault()
      event.stopPropagation()
      dismiss()
      host.focus()
    }, options)
    window.addEventListener('resize', dismiss, options)
    host.area.append(menu)
    menu.showPopover()
    const rect = menu.getBoundingClientRect()
    menu.style.left = Math.max(4, Math.min(x, innerWidth - rect.width - 4)) + 'px'
    menu.style.top = (y >= rect.height + 12 ? y - rect.height - 8 : y + 8) + 'px'
    menu.focus({ preventScroll: true })
  }
}
