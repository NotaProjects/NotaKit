<script setup lang="ts">
import { onMounted, shallowRef, watch } from 'vue'
import { toolPage, type ToolRequest, type ToolPage, type NotaEditorInstance } from './api'
import { hostGroup } from './controls/host/hosts'
import { prepareHints } from './controls/hints'
import ToolPanel from './controls/panels/ToolPanel.vue'
import './styles/editor.css'

const props = defineProps<{
  editor: NotaEditorInstance
  request: ToolRequest
  theme?: string
  hideModes?: boolean
}>()
defineEmits<{ close: [] }>()
const page = shallowRef<ToolPage>(toolPage(props.request))
// 父组件用对象字面量传 request 时，普通重渲染也应保留面板内的选段和表单。
watch([() => props.editor, () => props.request.kind, () => props.request.settingsSection, () => props.request.category, () => props.request.at,
  () => props.request.bar, () => props.request.mark, () => props.request.staff, () => props.request.before, () => props.request.markName],
  () => { page.value = toolPage(props.request) })
onMounted(prepareHints)
</script>

<template>
  <div v-if="editor.ready" :key="hostGroup(editor).key" class="nk-editor nk-theme" :style="{ '--nk-brand': theme }"
    :inert="!!editor.error">
    <ToolPanel :key="[page.kind, page.settingsSection, page.at, page.bar, page.mark, page.staff, page.before, request.kind, request.category, request.markName].join('/')"
      :page="page" :numeric="editor.state.numeric" :editor="editor" :expanded="false" standalone
      :hide-modes="hideModes" @switch="page = $event" @close="$emit('close')" />
  </div>
</template>
