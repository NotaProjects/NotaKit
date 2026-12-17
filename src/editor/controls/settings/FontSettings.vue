<script setup lang="ts">
import { computed, ref, useId, watch } from 'vue'
import { Bold, Italic, RotateCcw } from '@lucide/vue'
import type { NotaEditorInstance } from '../../api'
import type { FontRole, PrintFont, PrintFonts } from '../../../engine/input'

const { editor } = defineProps<{ editor: NotaEditorInstance }>()
const names = {
  title: '标题', subtitle: '副标题', credit: '署名', lyric: '歌词',
  note: '简谱数字', keyMeter: '简谱调拍号', expression: '表情与速度文字',
}
const families = ['NotaTinos', '宋体', '黑体', '楷体', '仿宋', 'PingFang SC', 'Songti SC', 'Kaiti SC',
  'Microsoft YaHei', 'SimSun', 'KaiTi', 'Arial', 'Times New Roman', 'serif', 'sans-serif']
const list = useId()
const role = ref<FontRole>('title')
const fonts = computed<PrintFonts>(() => editor.state.print.fonts ?? {})
const font = computed<PrintFont>(() => fonts.value[role.value] ?? {})
const family = ref('')
const size = ref('')
const bold = computed(() => font.value.bold ?? (role.value === 'note' || role.value === 'keyMeter' ||
  (role.value === 'title' && editor.mode === 'jianpu')))
const error = ref('')
watch([font, role], () => {
  family.value = font.value.family ?? ''
  size.value = font.value.size?.slice(0, -2) ?? ''
  error.value = ''
}, { immediate: true })
function apply(change?: PrintFont) {
  const next = { ...fonts.value }
  const value = change ? { ...font.value, ...change } : {}
  if (Object.values(value).some(v => v !== undefined)) next[role.value] = value
  else delete next[role.value]
  if (editor.setPrint({ fonts: next })) error.value = ''
}
function setFamily() {
  const name = family.value.trim()
  if (name && (name.length > 160 || name.split(',').some(s => !s.trim()) || /[^\p{L}\p{N} _.,()·-]/u.test(name))) {
    error.value = '请填写字体名称，多个字体用英文逗号分隔'
    return
  }
  apply({ family: name || undefined })
}
function setSize() {
  const n = size.value.trim()
  if (n && (!/^\d+(\.\d+)?$/.test(n) || Number(n) < 1 || Number(n) > 288)) {
    error.value = '字号应为 1 至 288 pt'
    return
  }
  apply({ size: n ? n + 'pt' : undefined })
}
</script>

<template>
  <section class="fonts" aria-label="字体设置">
    <div class="fields">
      <label>应用于
        <select v-model="role">
          <option v-for="(name, key) in names" :key="key" :value="key">{{ name }}</option>
        </select>
      </label>
      <label class="family">字体名称
        <input v-model="family" :list="list" placeholder="默认字体" @change="setFamily" @keydown.enter.prevent="setFamily" />
        <datalist :id="list"><option v-for="name in families" :key="name" :value="name" /></datalist>
      </label>
      <label>字号 (pt)
        <input v-model="size" class="size" inputmode="decimal" placeholder="自动" @change="setSize" @keydown.enter.prevent="setSize" />
      </label>
      <button aria-label="粗体" :aria-pressed="bold" @click="apply({ bold: !bold })"><Bold /></button>
      <button aria-label="斜体" :aria-pressed="!!font.italic" @click="apply({ italic: !font.italic })"><Italic /></button>
    </div>
    <div class="actions">
      <button :disabled="!fonts[role]" @click="apply()"><RotateCcw />恢复此项</button>
      <button :disabled="!Object.keys(fonts).length" @click="editor.setPrint({ fonts: {} })">全部恢复默认</button>
    </div>
    <p v-if="error" role="alert">{{ error }}</p>
  </section>
</template>

<style scoped>
.fonts { color: var(--nk-muted); font-size: 13px; padding-top: 10px; }
.fields { display: grid; grid-template-columns: auto minmax(0, 1fr) auto auto auto; align-items: end; gap: 8px; }
.actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
label { display: grid; gap: 5px; min-width: 0; }
@container (max-width: 490px) {
  .fields { grid-template-columns: 68px 34px 34px minmax(0, 1fr); }
  .fields label:first-child { grid-column: 1 / 4; }
  .family { grid-column: 4; }
}
@container (max-width: 325px) {
  .fields label:first-child, .family { grid-column: 1 / -1; }
}
select, input, button {
  min-width: 0; height: 34px; box-sizing: border-box; padding: 0 8px;
  border: 1px solid var(--nk-line); border-radius: 6px; background: var(--nk-surface);
  color: var(--nk-text); font: inherit;
}
input { width: 100%; }
.size { width: 68px; }
button { display: flex; align-items: center; gap: 5px; cursor: pointer; }
button svg { width: 16px; height: 16px; }
button[aria-pressed=true] { background: var(--nk-accent); color: white; border-color: var(--nk-accent); }
button:disabled { opacity: .5; cursor: default; }
.actions { margin-top: 8px; }
.actions button { border: 0; padding: 0 4px; height: 29px; }
p { margin: 5px 0 0; line-height: 1.6; }
[role=alert] { color: var(--nk-danger); }
</style>
