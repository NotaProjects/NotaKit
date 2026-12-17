import { createApp, h, ref } from 'vue'
import { useNotaEditor, NotaView } from '@notakit/vue'
import '@notakit/vue/style.css'
// 将官方控件源码当作外部消费者打包，只有上面的公开入口可以提供编辑能力。
import { NotaKeyboard, NotaToolbar } from '../../src/editor/controls/editorControls'
import { NotaDynamicPanel } from '../../src/editor/controls/panelComponents'
import { keydown } from '../../src/editor/keyboard/keyboard'

createApp({
  setup() {
    const editor = useNotaEditor()
    const { state } = editor
    const source = ref('[nota time=4/4] C4 D4 E4 F4 | !toTime(3/4) A4 B4 C5')
    const request = ref()
    const onRequestTool = tool => { request.value = tool }
    const button = (label, onClick, disabled = false) => h('button', { onClick, disabled }, label)
    return () => [
      h('header', h(NotaToolbar, { editor, onRequestTool })),
      h(NotaView, { id: 'target', editor, source: source.value, onRequestTool,
        'onUpdate:source': value => { source.value = value } }),
      h('output', { id: 'custom-state' }, state.selected + ' · ' + state.duration),
      h('div', { onKeydown: event => keydown(event, editor, state.numeric) }, [
        button('自定义八分', () => editor.setDuration('eighth')),
        button('自定义 G4', () => editor.writePitch({ step: 'G', octave: 4 }), !editor.canWritePitch),
        button('自定义撤销', editor.undo, !editor.canUndo),
      ]),
      request.value && h('aside', request.value.kind === 'dynamic'
        ? h(NotaDynamicPanel, { editor, onClose: () => { request.value = undefined } })
        : button('自定义变拍', () => {
          editor.setSignature('time', '6/8', request.value)
          request.value = undefined
        })),
      h('footer', h(NotaKeyboard, { editor, onRequestTool })),
      h('pre', source.value),
      h(NotaView, { editor, readonly: true }),
    ]
  },
}).mount('#app')
