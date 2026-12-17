<script setup>
import { computed, reactive } from 'vue'
import { NotaKeyboard, NotaToolbar, NotaView, useNotaEditor } from '../../.generated/vue/index.js'
import '../../.generated/vue/style.css'

const ui = reactive({ source: 'C4 D4 E4', editing: false, updates: 0, errors: 0 })
const editor = useNotaEditor({
  get layoutOptions() { return ui.layoutOptions },
  get panelLayout() { return ui.panelLayout },
})
const source = computed({
  get: () => ui.source,
  set(value) {
    ui.updates++
    ui.source = value
  },
})
window.fixture = { editor, ui }
</script>

<template>
  <header><NotaToolbar :editor="editor" /></header>
  <NotaView v-if="ui.mirror" id="original" :editor="editor" readonly :layout-options="{ pagination: 'source', showHeader: true }" />
  <NotaView id="target" :layout-options="ui.viewOptions" v-model:source="source" :editor="ui.editing ? editor : null" @source-error="ui.errors++" />
  <footer><NotaKeyboard :editor="editor" /></footer>
</template>
