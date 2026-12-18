<script setup lang="ts">
import { ref } from 'vue'
import { ArrowUpRight } from '@lucide/vue'
import { NotaView, useNotaEditor } from '@notakit/vue'
import { samples } from '../examples/samples'

defineProps<{ docs: string }>()
const state = ref('学生卷面')
const source = ref(samples['旋律补写'])
const editor = useNotaEditor()
</script>

<template>
  <div class="paper-band">
    <section class="wrap chapter" id="C">
      <h2><b>C</b>印在纸上</h2>
      <div class="site-switch">
        <button v-for="label in ['教师编辑', '学生卷面', '打印预览']" :key="label"
          :aria-pressed="state === label" @click="state = label">{{ label }}</button>
      </div>
      <div class="proof">
        <article>
          <div v-if="state === '打印预览'" class="measure"><span>0</span><span>线距 2 mm</span><span>150 mm</span></div>
          <strong>三、听辨并补写旋律（8 分）</strong>
          <NotaView :editor="state === '教师编辑' ? editor : null" v-model:source="source" />
        </article>
        <aside>
          <h3>从一张乐理试卷开始</h3>
          <p>我们最初做 NotaKit，是为了方便老师在出卷时插入乐谱。学生要在纸上写音符，谱线隔多远、每小节留多宽，都得按毫米算。</p>
          <p>后来，题干里只需要谱面，切换题目时又希望共用一套工具栏。编辑器就这样逐渐拆成了可以自由组合的组件。</p>
          <a :href="docs + 'vue.md#在试卷中切换编辑目标'">试卷接入示例 <ArrowUpRight /></a>
        </aside>
      </div>
    </section>
  </div>
</template>
