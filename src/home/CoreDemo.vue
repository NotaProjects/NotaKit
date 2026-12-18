<script setup lang="ts">
import { ref } from 'vue'
import { ArrowUpRight, Play } from '@lucide/vue'
import { renderSvg } from '@notakit/core'

defineProps<{ docs: string }>()
const notes = 'C4 D4 E4 F4 | G4 G4 C5/2'
const snippets = {
  JavaScript: `import { renderSvg } from '@notakit/core'

const svg = await renderSvg(
  '${notes}',
  { mode: 'jianpu' }
)`,
  Rust: `use nota_core::{render_svg, RenderOptions, View};

let score = nota_script::parse("${notes}")?;
let svg = render_svg(&score, RenderOptions {
    mode: Some(View::Jianpu),
    ..Default::default()
})?;`,
  命令行: `printf '${notes}' |
  nota-svg --mode jianpu > melody.svg`,
}
const lang = ref<keyof typeof snippets>('JavaScript')
const url = ref('')
const key = ref(0)
const error = ref(false)
async function run() {
  try {
    error.value = false
    const svg = await renderSvg(notes, { mode: 'jianpu' })
    url.value = 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg)
    key.value++
  } catch {
    error.value = true
  }
}
</script>

<template>
  <div class="night">
    <section id="D" class="wrap chapter">
      <h2><b>D</b>不挂界面，也能出图 <i>tacet</i></h2>
      <p>在浏览器或 Node.js 中调用 @notakit/core，也可以用 Rust 或命令行批量生成 SVG。</p>
      <div class="split">
        <div>
          <div class="site-switch">
            <button v-for="(_, name) in snippets" :key="name" :aria-pressed="lang === name" @click="lang = name">{{ name }}</button>
          </div>
          <pre>{{ snippets[lang] }}</pre>
          <a :href="docs + 'core.md'">独立出图文档 <ArrowUpRight /></a>
        </div>
        <div class="output">
          <a v-if="url" :href="url" download="melody.svg"><img :key="key" alt="下载生成的简谱 SVG" :src="url" /></a>
          <button @click="run"><Play />{{ url ? '重新生成' : '在浏览器中生成 SVG' }}</button>
          <span role="alert" v-if="error">生成失败，请重试。</span>
        </div>
      </div>
    </section>
  </div>
</template>
