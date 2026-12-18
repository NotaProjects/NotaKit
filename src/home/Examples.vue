<script setup lang="ts">
import { ref } from 'vue'
import { ArrowUpRight } from '@lucide/vue'
import { NotaKeyboard, NotaToolbar, NotaView, useNotaEditor } from '@notakit/vue'
import { syntaxSamples } from '../examples/samples'

const editor = useNotaEditor({ source: '[nota time=4/4] C4/8 D4/8 E4 G4 E4 | F4/8 G4/8 A4 G4/2 |]' })
const toolbar = ref(true)
const keyboard = ref(true)
const samples = ['音高与时值', '三连音', '简谱与歌词', '考试留空'] as const
const source = ref(syntaxSamples[samples[0]])
const script = useNotaEditor()
</script>

<template>
  <section class="wrap chapter" id="A">
    <h2><b>A</b>拆开，再拼回去</h2>
    <p>点组件名可以收起工具栏或软键盘。三个组件共用一个编辑实例，试试用软键盘输入，再从工具栏撤销。</p>
    <div class="pieces nk-theme">
      <div class="part" :class="{ folded: !toolbar }">
        <button :aria-pressed="toolbar" @click="toolbar = !toolbar">NotaToolbar</button>
        <NotaToolbar v-if="toolbar" :editor="editor" hide-modes />
      </div>
      <div class="part">
        <span>NotaView</span>
        <NotaView :editor="editor" />
      </div>
      <div class="part" :class="{ folded: !keyboard }">
        <button :aria-pressed="keyboard" @click="keyboard = !keyboard">NotaKeyboard</button>
        <NotaKeyboard v-if="keyboard" :editor="editor" hide-modes />
      </div>
    </div>
    <div class="links">
      <a href="./playground/#editor">完整编辑器 <ArrowUpRight /></a>
      <a href="./playground/#inline">题干与选项插谱 <ArrowUpRight /></a>
      <a href="./playground/#exam">乐理试卷 <ArrowUpRight /></a>
      <a href="./playground/#floating">浮动工具栏 <ArrowUpRight /></a>
      <a href="./playground/#headless">自定义控件 <ArrowUpRight /></a>
    </div>
  </section>
  <section class="wrap chapter" id="B">
    <h2><b>B</b>用 NotaScript 写谱</h2>
    <p>把谱码里的 C4 改成 E4，或选中谱面上的音符再按上下方向键。谱码和乐谱会一起更新。</p>
    <div class="site-switch">
      <button v-for="label in samples" :key="label" :aria-pressed="source === syntaxSamples[label]"
        @click="source = syntaxSamples[label]">{{ label }}</button>
    </div>
    <div class="split live">
      <textarea aria-label="NotaScript 谱码" spellcheck="false" v-model="source" :aria-invalid="!!script.error"></textarea>
      <NotaView :editor="script" v-model:source="source" />
    </div>
    <p v-if="script.error" role="alert">{{ script.error }}</p>
    <a href="./playground/#view">更多谱码示例 <ArrowUpRight /></a>
  </section>
</template>
