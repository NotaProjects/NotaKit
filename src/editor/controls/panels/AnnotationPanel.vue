<script setup lang="ts">
import { computed, ref } from 'vue'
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
    <strong>{{ labels[name] ?? name }}</strong>
    <button @click="apply(true)">删除记号</button>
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
