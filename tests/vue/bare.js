import { createApp, h, isReadonly } from 'vue'
import { useNotaEditor } from '@notakit/vue'
import '@notakit/vue/style.css'

createApp({
  setup() {
    const editor = useNotaEditor({ source: 'C4 D4 E4' })
    const { state } = editor
    window.bare = { editor, readonly: () => isReadonly(state) && isReadonly(state.selection.indices) }
    return () => editor.ready && h('output', state.selection.count + ' · ' + editor.getSource())
  },
}).mount('#app')
