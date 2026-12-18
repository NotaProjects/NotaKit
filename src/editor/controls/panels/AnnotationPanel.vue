<script setup lang="ts">
import { computed, ref } from 'vue'
import { Trash2 } from '@lucide/vue'
import NotaGlyph from '../../marks/NotaGlyph.vue'
import type { NotaEditorInstance } from '../../api'
import MarkValue from './MarkValue.vue'
import { labels } from '../../marks/catalog'

const props = defineProps<{ editor: NotaEditorInstance; mark: number }>()
const emit = defineEmits<{ close: [] }>()
const point = computed(() => props.editor.getAnnotation(props.mark))
const name = computed(() => point.value.name)
const text = ref(point.value?.args[0] ?? '')
const error = ref('')
function apply(deleting = false) {
  try {
    props.editor.setAnnotation(props.mark, deleting ? null : text.value)
    emit('close')
  } catch (e) {
    error.value = (e as Error).message
  }
}
</script>
<template>
  <div class="nk-switch-head">
    <strong>
      <NotaGlyph v-if="name === 'coda' || name === 'segno'" :name="name" :size="30" />
      {{ labels[name] ?? name }}
    </strong>
    <button type="button" class="remove" @click="apply(true)"><Trash2 />删除记号</button>
  </div>
  <form
    v-if="point?.args.length && ['text', 'below', 'chord', 'function', 'roman'].includes(name)"
    @submit.prevent="apply()"
  >
    <MarkValue :kind="name" label="记号内容" v-model="text" />
    <button type="submit">确定</button>
  </form>
  <p v-if="error" role="alert">{{ error }}</p>
</template>
<style scoped>
strong { display:flex; align-items:center; overflow-wrap:anywhere }
strong :deep(svg) { fill:currentColor; margin-inline:-9px -3px }
.nk-switch-head .remove {
  flex:none; margin-left:auto; color:var(--nk-danger); border:1px solid var(--nk-line); background:var(--nk-surface)
}
.nk-switch-head .remove:hover {
  color:var(--nk-danger); border-color:currentColor;
  background:color-mix(in srgb, var(--nk-danger) 12%, var(--nk-surface))
}
form {
  display: flex;
  gap: 8px;
}
input {
  min-width: 0;
  height: 36px;
  border: 1px solid var(--nk-line);
  padding: 0 10px;
  border-radius: 6px;
}
form button {
  color: var(--nk-on-accent);
  background: var(--nk-accent);
}
</style>
