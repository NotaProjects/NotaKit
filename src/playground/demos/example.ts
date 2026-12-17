import { defaultTheme } from '../settings/theme'
import type { Display } from '../../notation'
import inline from './InlineDemo.vue?raw'
import type { KeyboardTool, PanelMode, LayoutOptions } from '../../index'
import type { Scene } from '../scenes'
import headless from './HeadlessDemo.vue?raw'
import floating from './floating.ts?raw'
import motion from '../../editor/controls/host/floating.ts?raw'

// 防止歌词里的 HTML 结束标签截断复制出去的单文件组件。
function literal(value: unknown) {
  return JSON.stringify(value, null, 2).replaceAll('<', '\\u003c')
}

interface Config {
  theme: string
  inputMode: 'keyboard' | 'compact'
  panelMode: PanelMode
  hideModes: boolean
  keyboardTools: KeyboardTool[]
}

export function vueExample(preview: boolean, source: string, mode?: Display, layout: LayoutOptions = {}, config?: Config) {
  const attrs: string[] = []
  const options = []
  if (layout.showHeader === false) options.push('showHeader: false')
  if (layout.pagination === 'continuous') options.push("pagination: 'continuous'")
  if (layout.columnWidthMm) options.push('columnWidthMm: ' + layout.columnWidthMm)
  if (options.length) attrs.push(':layout-options="{ ' + options.join(', ') + ' }"')
  if (mode) attrs.push(`mode="${mode}"`)
  if (config) {
    if (config.theme !== defaultTheme) attrs.push(`theme="${config.theme}"`)
    if (config.inputMode !== 'keyboard') attrs.push(`input-mode="${config.inputMode}"`)
    if (config.panelMode !== 'auto') attrs.push(`panel-mode="${config.panelMode}"`)
    if (config.hideModes) attrs.push('hide-modes')
    if (config.keyboardTools.length) attrs.push(`:keyboard-tools="[${config.keyboardTools.map(key => `'${key}'`).join(', ')}]"`)
  }

  const component = preview ? 'NotaView' : 'NotaEditor'
  const text = literal(source)
  return `<script setup>
${preview ? '' : "import { ref } from 'vue'\n"}import { ${component} } from '@notakit/vue'
import '@notakit/vue/style.css'

const source = ${preview ? text : `ref(${text})`}
</script>

<template>
  <${component} ${preview ? ':' : 'v-model:'}source="source"${attrs.map(attr => '\n    ' + attr).join('')} />
</template>`
}

export function compositionExample(scene: Scene) {
  if (scene.kind === 'inline') return inline
    .replace("from '../../index'", "from '@notakit/vue'\nimport '@notakit/vue/style.css'")
    .replace("const scores = defineModel<string[]>('scores', { required: true })", () => `const scores = ref(${literal(scene.scores)})`)
  if (scene.kind === 'headless') return headless
    .replace("from '../../index'", "from '@notakit/vue'\nimport '@notakit/vue/style.css'")
    .replace("const source = defineModel<string>('source', { required: true })", () => `const source = ref(${literal(scene.source)})`)
    .replace('defineProps<{ toolbar: boolean; keyboard: boolean }>()', `const toolbar = ${scene.toolbar}\nconst keyboard = ${scene.keyboard}`)
  const exam = scene.kind === 'exam'
  const data = exam
    ? `const active = ref(${scene.active})
const questions = ref(${literal(scene.questions)})`
    : `const source = ref(${literal(scene.source)})
const { floating, handle, reset } = useFloatingToolbar()`
  const content = exam
    ? `  <NotaToolbar v-if="active >= 0 && toolbar" :editor="editor" hide-modes />
  <article v-for="(q, i) in questions" :key="i" @click="active = i">
    <h3>{{ i + 1 }}. {{ q.title }}</h3>
    <button @click.stop="active = active === i ? -1 : i">
      {{ active === i ? '完成' : '编辑' }}
    </button>
    <NotaView v-model:source="q.source" :editor="active === i ? editor : null" />
  </article>`
    : `  <div v-if="toolbar" ref="home" class="home">
    <button v-if="floating" class="return-here" @click="reset">点击归位</button>
    <Teleport to="body" :disabled="!floating">
      <div ref="panel" :style="floating" class="floating">
        <div class="grip">
          <button class="handle" v-on="handle">拖动工具栏</button>
          <button @click="reset">归位</button>
        </div>
        <NotaToolbar :editor="editor" />
      </div>
    </Teleport>
  </div>
  <NotaView v-model:source="source" :editor="editor" />`
  // 复用演示中的指针捕获、方向键与边界处理，让复制的示例可以独立运行。
  const drag = exam ? '' : `

<script lang="ts">
${floating.trim().replace("import { useFloatingPanel } from '../../editor/controls/host/floating'", motion.trim())}
</script>`
  return `<script setup lang="ts">
import { ref } from 'vue'
import { NotaKeyboard, NotaToolbar, NotaView, useNotaEditor } from '@notakit/vue'
import '@notakit/vue/style.css'

const editor = useNotaEditor()
const toolbar = ref(${scene.toolbar})
const keyboard = ref(${scene.keyboard})
${data}
</script>

<template>
  <div class="editor">
    <button @click="toolbar = !toolbar">{{ toolbar ? '隐藏工具栏' : '显示工具栏' }}</button>
${content.replace(/^/gm, '  ')}
    <footer${exam ? ' v-if="active >= 0"' : ''}>
      <button @click="keyboard = !keyboard">{{ keyboard ? '收起软键盘' : '展开软键盘' }}</button>
      <NotaKeyboard v-if="keyboard" :editor="editor"${exam ? ' hide-modes' : ''} />
    </footer>
  </div>
</template>

<style scoped>
.editor { display: flex; flex-direction: column; min-height: 100dvh }
.editor > button { align-self: start }
footer { margin-top: auto; position: sticky; bottom: 0; z-index: 2; background: white }
${exam ? 'article { cursor: pointer; break-inside: avoid }' : `.home { width: min(900px, 100%); margin-inline: auto }
.return-here { width: 100%; height: 100%; border: 1px dashed gray; cursor: pointer }
.floating { width: min(900px, 94vw); max-width: 100%; max-height: 100dvh; z-index: 3;
  overflow: auto; background: white; border-radius: 10px; box-shadow: 0 4px 20px #142e5526 }
.grip { display: flex; position: sticky; top: 0; z-index: 1; background: white }
.handle { flex: 1; cursor: grab; touch-action: none; user-select: none }`}
@media print {
  button, footer, .home, .floating { display: none }
  .editor { display: block; min-height: 0 }
}
</style>${drag}`
}
