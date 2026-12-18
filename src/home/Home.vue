<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { ArrowRight, ArrowUpRight, Globe } from '@lucide/vue'
import HeroScore from './HeroScore.vue'
import Examples from './Examples.vue'
import Paper from './Paper.vue'
import CoreDemo from './CoreDemo.vue'
import Engine from './Engine.vue'

const repo = 'https://github.com/VisoTC/NotaKit'
const otherSite = new Map([
  ['notakit.tonyliu.net', { label: '国际站', url: 'https://visotc.github.io/NotaKit/' }],
  ['visotc.github.io', { label: '中国大陆站', url: 'https://notakit.tonyliu.net/' }],
]).get(location.hostname)
const docs = repo + '/blob/main/docs/'
const version = import.meta.env.VITE_NOTAKIT_VERSION
const sections = [['A', '组合'], ['B', '谱码'], ['C', '纸面'], ['D', '出图'], ['E', '引擎']]
const current = ref('')
function track() {
  current.value = sections.filter(([id]) => document.getElementById(id)!.getBoundingClientRect().top < innerHeight * .35).at(-1)?.[0] ?? ''
}
onMounted(() => { track(); window.addEventListener('scroll', track, { passive: true }) })
onUnmounted(() => window.removeEventListener('scroll', track))
</script>

<template>
  <header>
    <nav class="wrap">
      <a class="site-logo" href="#top">NotaKit</a>
      <div class="index">
        <a v-for="[id, name] in sections" :key="id" :href="'#' + id" :aria-current="current === id ? 'location' : undefined"><b>{{ id }}</b>{{ name }}</a>
      </div>
      <a href="./playground/">Playground <ArrowUpRight /></a>
      <a href="https://nota.tonyliu.net/"><span class="studio-name">Nota <span>Studio</span></span> <ArrowUpRight /></a>
      <a :href="docs + 'vue.md'">文档</a>
      <a :href="repo">GitHub <ArrowUpRight /></a>
      <a v-if="otherSite" class="site-switcher" :href="otherSite.url">
        <Globe />{{ otherSite.label }}<ArrowUpRight />
      </a>
    </nav>
  </header>
  <main id="top">
    <div class="wrap hero">
      <h1>把乐谱写进你的应用</h1>
      <p>NotaKit 是一套可自由组合的 Vue 3 乐谱编辑与展示组件。<br />在 Nota Studio 里写谱、试听和打印，在 Playground 里试用组件、生成接入代码。</p>
      <div class="actions">
        <a class="primary studio-action" href="https://nota.tonyliu.net/"><span>打开 Nota <span>Studio</span></span> <ArrowUpRight /></a>
        <a href="./playground/">打开 Playground <ArrowUpRight /></a>
        <a href="#start">快速接入 <ArrowRight /></a>
      </div>
      <HeroScore />
    </div>
    <Examples />
    <Paper :docs="docs" />
    <CoreDemo :docs="docs" />
    <Engine />
    <section id="start" class="wrap chapter">
      <h2>开始使用 NotaKit</h2>
      <p>在 <a href="./playground/#setup">Playground 配置组件</a>，复制生成的 Vue 示例。<br />在仓库中运行 <code>pnpm engine</code> 和 <code>pnpm pack:vue</code>，将生成的组件包安装到 Vue 3 项目。</p>
      <div class="links">
        <a v-for="[label, path] in [['Vue 接入', 'vue'], ['NotaCore', 'core'], ['播放与试听', 'audio'], ['格式转换', 'formats'], ['谱码语法', 'music-syntax'], ['数据模型', 'score-model'], ['能力与限制', 'capabilities']]" :key="path" :href="docs + path + '.md'">{{ label }} <ArrowUpRight /></a>
      </div>
      <p class="small"><code>@notakit/formats</code> 支持 MusicXML / MXL、ABC、番茄简谱和 JP-Word 的基础读写，也可导出 MIDI。</p>
    </section>
  </main>
  <footer class="wrap">
    <i>Fine</i>
    <span>本页所有乐谱均由 NotaCore 排版。</span>
    <a :href="repo + '/blob/main/LICENSE'">Apache-2.0</a>
    <a :href="repo + '/blob/main/THIRD_PARTY.md'">第三方许可</a>
    <span>{{ version }}</span>
  </footer>
</template>
