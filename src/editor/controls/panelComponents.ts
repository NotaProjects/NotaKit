import { defineComponent, h, type PropType } from 'vue'
import type { NotaEditorInstance, ScoreTarget, ToolRequest } from '../api'
import NotaPanel from '../NotaPanel.vue'

function panel(name: string, kind: ToolRequest['kind']) {
  return defineComponent({
    name,
    props: {
      editor: { type: Object as PropType<NotaEditorInstance>, required: true },
      target: Object as PropType<ScoreTarget>,
      theme: String,
    },
    emits: ['close'],
    setup(props, { emit }) {
      return () => h(NotaPanel, {
        editor: props.editor, theme: props.theme, request: { ...props.target, kind }, onClose: () => emit('close'),
      })
    },
  })
}

export const NotaDynamicPanel = /* @__PURE__ */ panel('NotaDynamicPanel', 'dynamic')
export const NotaArticulationPanel = /* @__PURE__ */ panel('NotaArticulationPanel', 'playing')
export const NotaKeyPanel = /* @__PURE__ */ panel('NotaKeyPanel', 'key')
export const NotaTimePanel = /* @__PURE__ */ panel('NotaTimePanel', 'time')
export const NotaClefPanel = /* @__PURE__ */ panel('NotaClefPanel', 'clef')
export const NotaTupletPanel = /* @__PURE__ */ panel('NotaTupletPanel', 'tuplet')
export const NotaLyricsPanel = /* @__PURE__ */ panel('NotaLyricsPanel', 'lyrics')
