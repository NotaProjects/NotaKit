<script setup lang="ts">
import { ArrowRight, FolderOpen, CodeXml, FilePenLine, PanelsTopLeft, TextCursorInput } from '@lucide/vue'
import { ref, useTemplateRef } from 'vue'
import { NotaView } from '@notakit/vue'

defineEmits<{ open: [] }>()
defineProps<{ ready: boolean; resume: boolean; source: string }>()
const sample = useTemplateRef('sample')
const excerpt = ref(false)

// 只裁引导页的只读预览，按完整谱行取景，保留第一行上方的调拍号。
function previewReady(ok: boolean) {
  excerpt.value = false
  const svg = sample.value?.querySelector<SVGSVGElement>('.screen > svg')
  if (!ok || !svg) return
  const systems = svg.querySelectorAll('g.staff-system, g.system')
  if (systems.length <= 2) return
  const box = svg.viewBox.baseVal
  const height = box.height
  for (const system of Array.from(systems).slice(2)) system.remove()
  const ink = svg.getBBox()
  box.height = Math.min(height, ink.y + ink.height - box.y + box.width * 0.012)
  svg.removeAttribute('height')
  excerpt.value = true
}

const entries = [
  { hash: 'view', icon: CodeXml, title: '试试只读展示', text: '改一个音名，看看五线谱和简谱怎样变化。' },
  { hash: 'inline', icon: TextCursorInput, title: '在题干和选项里插谱', text: '点开一道选择题里的谱例，编辑后放回原处。' },
  { hash: 'exam', icon: FilePenLine, title: '给乐理试卷补写旋律', text: '在两道题之间切换，共用一套输入控件。' },
  { hash: 'floating', icon: PanelsTopLeft, title: '自己组合编辑器', text: '拖动浮动工具栏，试试软键盘。' },
  { hash: 'headless', icon: CodeXml, title: '自定义控件', text: '用自己写的按钮录入音符、标记力度。' },
]
</script>

<template>
  <section class="start" aria-label="Playground 引导">
    <h2>想从哪里开始？</h2>
    <p class="intro">这里用来试用组件、生成接入代码，不会自动保存乐谱。如果只是想写谱或编辑本地文件，直接去 <a href="https://nota.tonyliu.net/" target="_blank" rel="noopener"><span class="studio-name">Nota <span>Studio</span></span> <ArrowRight /></a>。</p>
    <div class="paths">
      <div class="writing">
        <h3>{{ resume ? '回到刚才的乐谱' : '动手写一段旋律' }}</h3>
        <p>{{ resume ? '切换演示可以保留修改，刷新页面后会恢复默认示例。' : '改几个《小星星》的音符，试试导出 SVG 乐谱。' }}</p>
        <div ref="sample" class="sample">
          <NotaView :source="source" :width="320" @ready="previewReady" />
          <small v-if="excerpt">仅预览前两行</small>
        </div>
        <div class="actions">
          <a class="primary" href="#editor">{{ resume ? '继续编辑' : '打开编辑器' }} <ArrowRight /></a>
          <a href="#setup">配置 Vue 组件 <CodeXml /></a>
        </div>
      </div>
      <div class="choices">
        <button :disabled="!ready" @click="$emit('open')">
          <FolderOpen />
          <span><strong>打开乐谱</strong>粘贴 NotaScript，或拖入 .nota 文件。</span>
          <ArrowRight />
        </button>
        <a v-for="item in entries" :key="item.hash" :href="'#' + item.hash">
          <component :is="item.icon" />
          <span><strong>{{ item.title }}</strong>{{ item.text }}</span>
          <ArrowRight />
        </a>
      </div>
    </div>
  </section>
</template>

<style scoped>
.start { max-width: 1040px; margin: clamp(24px, 6vh, 80px) auto; color: var(--ink); }
h2, h3, p { margin: 0; }
h2 { font: 700 clamp(34px, 4vw, 56px)/1.2 Georgia, 'Songti SC', 'Noto Serif CJK SC', serif; }
.intro { margin-top: 12px; }
.intro a { display: inline-flex; gap: 3px; vertical-align: middle; }
.paths { margin-top: 32px; display: grid; grid-template-columns: minmax(0, 1.12fr) minmax(0, 1fr); gap: 7%; }
.writing { display: flex; flex-direction: column; padding: 32px; background: #f5f7fb; border-radius: 10px; }
h3 { font-size: 24px; overflow-wrap: anywhere; }
p, .choices span { font-size: 15px; line-height: 1.7; color: var(--nk-muted); }
p { margin-top: 9px; }
.sample { flex: 1; display: grid; grid-template-columns: minmax(0, 1fr); align-content: center; gap: 10px; padding: 28px 0; text-align: center; color: var(--nk-muted); }
.sample :deep(.screen svg) { width: 100%; max-height: 200px; }
button { background: none; border: 0; cursor: pointer; text-align: left; font-family: inherit; }
a, button { display: flex; align-items: center; gap: 10px; color: var(--blue); font-size: 15px; font-weight: 500; text-decoration: none; }
.actions { display: flex; gap: 20px; align-items: center; flex-wrap: wrap; }
.actions a:hover { text-decoration: underline; text-underline-offset: 5px; }
.actions .primary { background: var(--blue); color: white; border-radius: 5px; padding: 12px 18px; }
.actions .primary:hover { background: #1549ac; text-decoration: none; }
a svg, button svg { width: 18px; height: 18px; flex: none; }
.choices { display: grid; border-top: 1px solid var(--line); }
.choices :is(a, button) { padding: 14px 0; border-bottom: 1px solid var(--line); gap: 18px; }
.choices :is(a, button) > svg:first-child { width: 23px; height: 23px; }
.choices span { flex: 1; font-weight: 400; }
strong { display: block; color: var(--ink); font-size: 18px; margin-bottom: 3px; }
.choices :is(a, button):hover strong { color: var(--blue); }
@media (max-width: 820px) {
  .start { margin-top: 24px; }
  .paths { grid-template-columns: minmax(0, 1fr); gap: 24px; margin-top: 24px; }
  .writing { padding: 20px; }
  .sample { padding: 22px 0; }
  .actions { gap: 14px; }
  .actions a { font-size: 14px; gap: 6px; }
  .actions .primary { padding: 10px 12px; }
  .choices :is(a, button) { gap: 12px; }
  .choices span { font-size: 14px; }
}
</style>
