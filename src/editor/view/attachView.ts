import { effectScope, onScopeDispose, watch } from 'vue'
import { attachScore } from '../interaction/scoreInteraction'
import { attachSymbols } from '../symbols/interaction'
import type { InteractionContext } from '../useNotaEditor'
import type { ViewHost } from './viewHost'
import '../styles/interaction.css'

// 会话可以在普通谱和独立符号间切换。同一视图同时只保留一套交互。
export function attachView(host: ViewHost, ctx: InteractionContext) {
  return watch([() => ctx.editor.value, () => ctx.editor.value.symbols], ([editor, symbols], _, cleanup) => {
    const scope = effectScope(true)
    cleanup(() => scope.stop())
    scope.run(() => {
      const events = new AbortController()
      const signal = events.signal
      const { area } = host
      area.classList.toggle('symbol-strip', symbols)
      area.setAttribute('aria-label', symbols ? '无谱线编辑区' : '乐谱编辑区')
      area.addEventListener('keydown', ctx.escapeTools, { capture: true, signal })
      onScopeDispose(() => {
        events.abort()
        area.classList.remove('symbol-strip')
        area.removeAttribute('aria-label')
        area.removeAttribute('aria-description')
        host.screen.classList.remove('entering', 'zoomed')
        delete host.screen.dataset.view
      })
      if (symbols) attachSymbols(host, editor, ctx, signal)
      else attachScore(host, editor, ctx, signal)
    })
  }, { immediate: true })
}
