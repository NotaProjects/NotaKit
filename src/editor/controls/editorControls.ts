import { defineComponent, h, type PropType } from 'vue'
import type { NotaEditorInstance, PanelMode, ToolRequest } from '../api'
import { hostGroup } from './host/hosts'
import Controls from './Controls.vue'

function controls(name: string, expanded: boolean, panelsOnly = false) {
  return defineComponent({
    name,
    props: {
      editor: { type: Object as PropType<NotaEditorInstance>, required: true },
      hideModes: Boolean,
      persistentCategories: Boolean,
      panelMode: String as PropType<PanelMode>,
      onRequestTool: Function as PropType<(request: ToolRequest) => void>,
      theme: String,
      switchable: Boolean,
    },
    emits: ['switch'],
    setup(props, { emit, slots }) {
      return () => {
        if (!props.editor.ready) return null
        return h(Controls, {
          key: hostGroup(props.editor).key, editor: props.editor, expanded, panelsOnly, hideModes: props.hideModes,
          panelMode: props.panelMode, onRequestTool: props.onRequestTool, persistentCategories: props.persistentCategories,
          theme: props.theme, switchable: props.switchable, onSwitch: () => emit('switch'),
        }, slots)
      }
    },
  })
}

export const NotaToolbar = /* @__PURE__ */ controls('NotaToolbar', false)
export const NotaKeyboard = /* @__PURE__ */ controls('NotaKeyboard', true)
export const NotaPanelHost = /* @__PURE__ */ controls('NotaPanelHost', false, true)
