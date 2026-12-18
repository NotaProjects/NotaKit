<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { NotaEditor, NotaView } from '@notakit/vue'

const scores = defineModel<string[]>('scores', { required: true })
const labels = ['题干', '选项 A', '选项 B', '选项 C', '选项 D']
const dialog = ref<HTMLDialogElement>()
const editing = ref(-1)
const draft = ref('')
const ready = ref(false)
const rendered = ref<boolean[]>([])
const printable = computed(() => editing.value < 0 && scores.value.every((_, i) => rendered.value[i]))
defineExpose({ printable })
function edit(index: number) {
  draft.value = scores.value[index]
  ready.value = false
  editing.value = index
  nextTick(() => dialog.value?.showModal())
}
function accept() {
  if (!ready.value || editing.value < 0) return
  if (draft.value !== scores.value[editing.value]) rendered.value[editing.value] = false
  scores.value = scores.value.map((score, i) => i === editing.value ? draft.value : score)
  dialog.value?.close()
}
</script>

<template>
  <article class="question">
    <p>1. 哪条旋律与下面的谱例节奏相同？
      <button type="button" aria-label="编辑题干谱例" @click="edit(0)">
        <NotaView inline :source="scores[0]" :width="180" @ready="rendered[0] = $event" />
      </button>
    </p>
    <div class="options">
      <button v-for="(score, i) in scores.slice(1)" :key="i" type="button"
        :aria-label="'编辑' + labels[i + 1] + '谱例'" @click="edit(i + 1)">
        {{ 'ABCD'[i] }}. <NotaView inline :source="score" :width="180" @ready="rendered[i + 1] = $event" />
      </button>
    </div>
    <dialog ref="dialog" aria-labelledby="score-title" @close="editing = -1">
      <div class="heading">
        <strong id="score-title">编辑{{ labels[editing] }}谱例</strong>
        <button type="button" @click="dialog?.close()">取消</button>
        <button type="button" class="accept" :disabled="!ready" @click="accept">确定</button>
      </div>
      <NotaEditor v-if="editing >= 0" v-model:source="draft" @ready="ready = $event" @source-error="ready = false" />
    </dialog>
  </article>
</template>

<style scoped>
.question { width: min(860px, 100%); margin: 36px auto; color: #1c2430; font: 18px/2 system-ui; }
.options { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 20px; }
button { padding: 8px 12px; font: inherit; color: inherit; cursor: pointer; border-radius: 6px; border: 1px solid transparent; background: transparent; }
p button { vertical-align: middle; max-width: 100%; }
.options button { display: flex; align-items: center; gap: 20px; }
.options button :deep(.nk-view) { min-width: 0; }
@media screen {
  .question > p button, .options button { background: #f5f7fb; }
  .question button:hover { border-color: #205bca; color: #205bca; }
}
dialog { width: min(920px, 92vw); box-sizing: border-box; padding: 16px; border-radius: 12px; border: 0; color: inherit; }
dialog::backdrop { background: #151e3355; }
.heading { display: flex; align-items: center; gap: 8px; margin-bottom: 12px; font: 15px system-ui; }
.heading strong { margin-right: auto; }
.heading .accept, .heading .accept:hover { background: #205bca; color: white; }
.accept:disabled { opacity: .5; cursor: default; }
@media screen and (max-width: 680px) {
  .question { margin-top: 12px; font-size: 16px; }
  p button { display: block; margin-top: 8px; }
  .options { grid-template-columns: minmax(0, 1fr); gap: 10px; }
  dialog { padding: 10px; max-width: 96vw; width: 96vw; }
}
@media print { dialog { display: none; } }
</style>
