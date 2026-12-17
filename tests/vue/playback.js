import { createApp, h, shallowRef, ref } from 'vue'
import { useNotaEditor, NotaView, NotaKeyboard } from '../../.generated/vue/index.js'
import '../../.generated/vue/style.css'

createApp({
  setup() {
    const editor = useNotaEditor({ source: '[nota time=4/4] C4 D4 R _/4 | <G4 C5>/1' })
    const cursor = shallowRef(null)
    const view = ref()
    const heard = []
    editor.onPlayback(e => {
      if (e.type === 'preview') heard.push(e.tones.map(t => t.pitch))
    })
    window.fixture = { editor, heard, cursor, view }
    return () => [
      h(NotaView, { id: 'target', editor, playback: cursor.value }),
      h(NotaView, { id: 'mirror', editor, playback: cursor.value, mode: 'mixed', readonly: true, ref: view }),
      h(NotaKeyboard, { editor }),
    ]
  },
}).mount('#app')
