<script setup lang="ts">
import { onMounted } from 'vue'
import { NotaView } from '@notakit/vue'
import { importNotaScore } from '@notakit/formats/notascore'
import { useStudio } from '../../composables/workspace'
import mozart from '../../../../src/examples/mozart-k265.nota?raw'
import { example } from '../../services/example'
import lesson from '../../examples/first-steps.notascore?raw'
import quartetPreview from '../../../../src/examples/cypresses-5.nota?raw'
import quartetScore from '../../examples/cypresses-5.notascore?raw'

const { editor, scoreFile, showExample, notify } = useStudio()
const emit = defineEmits<{ close: [] }>()
function loadScore(score: string) {
  const result = importNotaScore(score, { raw: true })
  if (!result.ok) throw Error(result.errors[0].message)
  editor.replaceScore(result.data)
}
async function choose(load: () => void) {
  emit('close')
  try { await scoreFile.switchTo(load) }
  catch (error) { notify((error as Error).message) }
}
const samples = [
  {
    id: 'first-steps', name: '认识 Nota Studio', detail: '纸飞机 · 20 个练习 · 4 页', width: 176,
    preview: '[nota time=4/4] !mp E4 G4 A4 G4 | !slur{E4/8 F4/8 G4} D4/2 | E4 G4 C5 B4 | A4/2 G4/2',
    load: () => loadScore(lesson),
  },
  { name: '溪边小曲', detail: '和弦与连线 · 4 页', width: 206, preview: example.split('!lineBreak')[0], load: showExample },
  {
    id: 'mozart-k265', name: '小星星变奏曲', detail: '莫扎特 · K.265 · 主题与十二变奏', width: 128,
    preview: '[nota time=2/4] !group(brace){!staff(upper,treble){C5 C5 | G5 G5 | A5 A5 | G5 G5} !staff(lower,bass){C3 C4 | E4 C4 | F4 C4 | E4 C4}}',
    load: () => editor.load(mozart),
  },
  { id: 'cypresses-5', name: '柏树 · 第五首', detail: '德沃夏克 · 弦乐四重奏', width: 192, preview: quartetPreview, load: () => loadScore(quartetScore) },
]

onMounted(() => {
  if (scoreFile.opened.value) return
  const sample = samples.find(item => item.id && location.hash === '#' + item.id)
  if (!sample) return
  // 只在首次进入时打开指定示例，返回欢迎页时不再重复加载。
  history.replaceState(history.state, '', location.pathname + location.search)
  choose(sample.load)
})
</script>

<template>
  <button v-for="sample in samples" :key="sample.name" :aria-label="'打开示例 ' + sample.name"
    :disabled="scoreFile.busy.value" @click="choose(sample.load)">
    <span class="excerpt" aria-hidden="true">
      <NotaView :source="sample.preview" :layout-options="{ showHeader: false, pagination: 'continuous', columnWidthMm: sample.width }" readonly />
    </span>
    <span class="caption"><b>{{ sample.name }}</b><small>{{ sample.detail }}</small></span>
  </button>
</template>

<style scoped>
button { display: block; width: 100%; height: auto; padding: 0; text-align: left; white-space: normal }
button + button { margin-top: 20px }
.excerpt {
  display: grid; grid-template-columns: minmax(0, 1fr); place-items: center; height: 116px; padding: 0 16px; overflow: hidden;
  background: #f3f2ef; border-radius: 3px; color-scheme: light; pointer-events: none;
}
.excerpt > span { width: 100%; min-width: 0 }
.excerpt :deep(svg) { width: 100%; max-height: 98px }
.caption { display: flex; align-items: baseline; gap: 12px; justify-content: space-between; padding: 9px 2px 5px }
b { font-size: 15px; font-weight: 550 }
small { color: var(--muted); font-size: 13px }
button:enabled:hover { background: transparent }
button:enabled:hover b { color: var(--accent) }
button:enabled:hover .excerpt { box-shadow: 0 0 0 2px var(--accent); background: white }
</style>
