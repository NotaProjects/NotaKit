<script setup lang="ts">
import { ArrowUpRight } from '@lucide/vue'
import { NotaView } from '@notakit/vue'
import excerpt from '../examples/cypresses-5.nota?raw'
</script>

<template>
  <section id="E" class="wrap chapter">
    <h2><b>E</b>在浏览器里排总谱</h2>
    <p>计拍、排版和演奏顺序由 Rust 引擎 NotaCore 计算，编译成 WASM 直接在浏览器里运行。</p>
    <div class="split">
      <figure>
        <NotaView :source="excerpt" :layout-options="{ columnWidthMm: 192 }" />
        <figcaption>德沃夏克《柏树》第五首 · 第 1–4 小节</figcaption>
      </figure>
      <div class="engine-copy">
        <h3>四个分部，七个声部</h3>
        <p>第一小节里，第二小提琴比第一小提琴早半拍进入。NotaCore 按准确拍位对齐各声部，同时处理连线和力度避让。</p>
        <p>在 Nota Studio 里打开完整的 33 小节总谱，按空格就能播放，遇到反复记号也会按演奏顺序跳转。</p>
        <a class="primary" href="https://nota.tonyliu.net/#cypresses-5" target="_blank" rel="noopener">在 Nota Studio 打开《柏树》总谱 <ArrowUpRight /></a>
        <p>看钢琴双谱表分页，可以打开莫扎特的<a href="https://nota.tonyliu.net/#mozart-k265" target="_blank" rel="noopener">《小星星变奏曲》<ArrowUpRight /></a>。</p>
      </div>
    </div>
  </section>
</template>

<style scoped>
figure { margin: 0; min-width: 0 }
figure :deep(.nk-canvas) { padding: 0 }
figure :deep(.screen svg) { width: 100% }
figcaption { margin-top: 16px; text-align: center; color: #625e57; font-size: 14px }
.engine-copy h3 { font-size: 25px }
.engine-copy p { margin: 14px 0 20px }
@media (max-width: 960px) {
  figure { width: min(100%, 580px); margin-inline: auto }
}
</style>
