import { createApp, h, reactive, ref } from 'vue'
import { NotaToolbar, NotaKeyboard, NotaView, useNotaEditor } from '../../.generated/vue/index.js'
import { NotaView as Mirror } from '../../.generated/vue/view.js'
import '../../.generated/vue/style.css'

const app = createApp({
  setup() {
    const changes = []
    const a = useNotaEditor({ source: 'C4 D4 E4', onSourceChange: s => changes.push(s) })
    const b = useNotaEditor({ source: 'G4' })
    const view = ref()
    const ui = reactive({ other: false, locked: false, show: true, detached: false, source: undefined })
    window.fixture = { a, b, ui, view, changes, unmount: () => app.unmount() }
    return () => {
      const editor = ui.other ? b : a
      return [
        h('header', [h(NotaToolbar, { editor })]),
        ui.show && h(NotaView, {
          editor: ui.detached ? null : editor, source: ui.source,
          ref: view, id: 'target', readonly: ui.locked, width: 380,
        }),
        h(NotaView, { editor: a, mode: 'mixed', width: 300, id: 'second' }),
        h(Mirror, { editor: a, readonly: true, id: 'mirror' }),
        h('footer', [h(NotaKeyboard, { editor })]),
      ]
    }
  },
})
app.mount('#app')
