<script setup lang="ts">
import { ArrowUpRight } from '@lucide/vue'

const version = import.meta.env.VITE_NOTAKIT_VERSION
const repo = 'https://github.com/VisoTC/NotaKit'
const links = [
  ['Studio 源码', repo + '/tree/main/studio'],
  ['Apache-2.0', repo + '/blob/main/LICENSE'],
  ['第三方许可', repo + '/blob/main/THIRD_PARTY.md'],
]
</script>

<template>
  <section class="about">
    <div class="brand">
      <strong class="wordmark">Nota <span>Studio</span></strong>
      <sup>by <a href="https://github.com/VisoTC" target="_blank" rel="noopener noreferrer">VisoTC</a></sup>
      <small v-if="version">{{ version }}</small>
    </div>
    <p>基于 NotaCore 和 Vue 3 的开源制谱工作台。</p>
    <p>作为 NotaKit 的完整应用示例，Studio 展示了引擎的多声部编辑、简五对照排版和自动分页能力。</p>
    <div class="links">
      <a v-for="[label, url] in links" :key="url" :href="url" target="_blank" rel="noopener noreferrer">
        {{ label }}<ArrowUpRight :size="14" aria-hidden="true" />
      </a>
    </div>
  </section>
</template>

<style scoped>
.about { padding: 20px 20px 2px }
.brand, .links { display: flex; align-items: baseline; gap: 14px; flex-wrap: wrap }
.brand { gap: 3px 10px; line-height: 1.2 }
.brand .wordmark { font-size: 26px }
.brand sup { align-self: flex-start; margin-top: 4px; font-size: 13px; color: var(--muted); white-space: nowrap }
.brand small { font: 400 12px ui-monospace, monospace }
p { margin: 5px 0 0; color: var(--muted); line-height: 1.6 }
p + p { margin-top: 10px; text-wrap: pretty }
.links { margin-top: 16px; border-top: 1px solid var(--border); padding-top: 14px; justify-content: space-between }
a { display: inline-flex; align-items: center; gap: 3px; color: var(--accent); text-decoration: none }
a:hover { text-decoration: underline }
</style>
