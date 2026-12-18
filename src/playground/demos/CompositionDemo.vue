<script setup lang="ts">
import { computed, nextTick, useTemplateRef } from 'vue'
import { Check, ChevronDown, ChevronUp, Grip, Keyboard, Pencil, RotateCcw } from '@lucide/vue'
import { NotaKeyboard, NotaToolbar, NotaView, useNotaEditor, type PanelLayout } from '@notakit/vue'
import { useFloatingToolbar } from './floating'
import type { Scene } from '../scenes'

const { scene } = defineProps<{ scene: Extract<Scene, { kind: 'exam' | 'floating' }> }>()
const panelLayout = defineModel<PanelLayout>('panelLayout', { required: true })
const editor = useNotaEditor({
  get panelLayout() { return panelLayout.value },
  onPanelLayoutChange: layout => { panelLayout.value = layout },
})
const { floating, handle, reset } = useFloatingToolbar()
const questions = useTemplateRef<HTMLElement>('questions')
const editing = computed(() => scene.kind !== 'exam' || scene.active >= 0)

function edit(index: number) {
  if (scene.kind !== 'exam' || index === scene.active) return
  scene.active = index
  if (index >= 0) nextTick(() => {
    editor.focus()
    questions.value?.children[index]?.scrollIntoView({ block: 'nearest' })
  })
}
</script>

<template>
  <section class="composition" :aria-label="scene.kind === 'exam' ? '乐理试卷' : '浮动工具栏编辑器'">
    <template v-if="scene.kind === 'exam'">
      <div v-if="editing && scene.toolbar" class="top-tools">
        <NotaToolbar :editor="editor" hide-modes />
      </div>
      <div ref="questions" class="questions">
        <article v-for="(q, i) in scene.questions" :key="i" :class="{ current: i === scene.active }"
          :aria-label="'第 ' + (i + 1) + ' 题'" @click="edit(i)">
          <div class="prompt">
            <h2><span>{{ i + 1 }}</span>{{ q.title }}</h2>
            <button type="button" @click.stop="edit(i === scene.active ? -1 : i)">
              <template v-if="i === scene.active"><Check />完成</template>
              <template v-else><Pencil />编辑</template>
            </button>
          </div>
          <NotaView v-model:source="q.source" :editor="scene.active === i ? editor : null" class="answer" />
        </article>
      </div>
    </template>

    <template v-else>
      <div v-if="scene.toolbar" ref="home" class="toolbar-home">
        <button v-if="floating" type="button" class="return-here" @click="reset">
          <RotateCcw />工具栏停靠位 · 点击归位
        </button>
        <Teleport to="body" :disabled="!floating">
          <div ref="panel" :style="floating" class="palette-box nk-theme">
            <div class="grip">
              <button type="button" v-on="handle" title="拖动或用方向键移动工具栏"><Grip />拖动工具栏</button>
              <button type="button" @click="reset"><RotateCcw />归位</button>
            </div>
            <NotaToolbar :editor="editor" />
          </div>
        </Teleport>
      </div>
      <div class="workspace">
        <NotaView v-model:source="scene.source" :editor="editor" class="sheet" />
      </div>
    </template>

    <div v-if="editing" class="dock">
      <button type="button" :aria-expanded="scene.keyboard" @click="scene.keyboard = !scene.keyboard">
        <Keyboard />{{ scene.keyboard ? '收起软键盘' : '展开软键盘' }}
        <ChevronDown v-if="scene.keyboard" /><ChevronUp v-else />
      </button>
      <NotaKeyboard v-if="scene.keyboard" :editor="editor" :hide-modes="scene.kind === 'exam'" />
    </div>
  </section>
</template>

<style scoped>
.composition { display: flex; flex: 1; flex-direction: column; gap: 10px; min-width: 0; }
.prompt, .prompt h2, .grip, .grip button, .prompt button, .dock > button {
  display: flex; align-items: center; gap: 7px;
}
.grip button, .prompt button, .dock > button {
  border: 0; padding: 0 10px; font: 500 13px system-ui; cursor: pointer; height: 34px;
  background: transparent; color: var(--nk-muted); white-space: nowrap;
}
.grip button:hover, .prompt button:hover, .dock > button:hover {
  background: var(--nk-accent-soft); color: var(--nk-accent);
}
:is(.grip, .prompt, .dock) > button svg, .return-here svg { width: 16px; height: 16px; }
.prompt { justify-content: space-between; }
.prompt h2 { font-size: 16px; font-weight: 600; margin: 0; gap: 10px; }
.prompt h2 span { font: 600 14px system-ui; }
.questions { display: grid; gap: 12px; grid-template-columns: minmax(0, 1fr); }
.questions article { break-inside: avoid; }
@media screen {
  .top-tools, article, .dock, .workspace, .palette-box {
    border: 1px solid var(--nk-line); border-radius: 12px; background: var(--nk-surface);
  }
  .top-tools, .dock, .palette-box { overflow: clip; }
  .top-tools { position: sticky; top: 0; z-index: 1; }
  .questions article { padding: 6px 16px 4px; cursor: pointer; scroll-margin-block: 140px 52px; }
  .questions ~ .dock { position: static; }
  .questions .current { border-color: var(--nk-accent); box-shadow: 0 0 0 2px var(--nk-accent-soft); cursor: auto; }
  .prompt h2 span {
    text-align: center; color: var(--nk-muted); background: var(--nk-raised);
    flex: none; width: 26px; line-height: 26px; border-radius: 7px;
  }
  .current h2 span, .current .prompt button { color: var(--nk-accent); background: var(--nk-accent-soft); }
  .prompt button { border-radius: 7px; }
  article .answer { box-sizing: border-box; padding: 8px; min-height: 96px; }
  article .answer.nk-view { display: grid; align-items: center; grid-template-columns: minmax(0, 1fr); }
  article .answer.nk-view :deep(svg) { width: 100%; margin: auto; }
  .workspace { flex: 1; }
  .toolbar-home { width: min(900px, 100%); margin-inline: auto; }
  .return-here {
    display: flex; align-items: center; justify-content: center; gap: 8px;
    width: 100%; height: 100%; border: 1px dashed var(--nk-muted); border-radius: 12px;
    background: transparent; color: var(--nk-muted); font: 500 14px system-ui; cursor: pointer;
  }
  .return-here:hover { border-color: var(--nk-accent); color: var(--nk-accent); background: var(--nk-accent-soft); }
  .workspace .sheet { box-sizing: border-box; min-height: 140px; padding-block: 22px; margin: 6px; }
  .palette-box {
    box-sizing: border-box; width: min(900px, 94vw); max-width: 100%; max-height: 100dvh; z-index: 3;
    overflow: auto; box-shadow: 0 2px 6px #18325608;
  }
  body > .palette-box { box-shadow: 0 8px 26px #1832561c, 0 1px 4px #18325612; }
  .grip { background: var(--nk-raised); border-bottom: 1px solid var(--nk-line); position: sticky; top: 0; z-index: 1; }
  .grip button:first-child { flex: 1; cursor: grab; touch-action: none; user-select: none; }
  .grip button:first-child:active { cursor: grabbing; }
  .dock {
    position: sticky; z-index: 2; bottom: 0; margin-top: auto; border-radius: 12px 12px 0 0;
    box-shadow: 0 -4px 18px #18325609;
  }
  .dock > button[aria-expanded=false] { margin-bottom: env(safe-area-inset-bottom); }
  .dock > button { width: 100%; justify-content: center; }
}
@media screen and (max-width: 650px) {
  .questions { gap: 10px; }
  .questions article { padding: 6px 8px 4px; }
  .prompt h2 { font-size: 14px; gap: 6px; }
  .composition .prompt button { padding-inline: 6px; }
  article .answer { padding-inline: 2px; min-height: 62px; }
  .workspace .sheet { margin: 0; padding: 15px 10px; min-height: 100px; }
  .dock > button { height: 40px; }
}
@media screen and (max-height: 700px) {
  .top-tools { position: static; }
}
@media print {
  .composition { display: block; }
  .composition .prompt button, .top-tools, .toolbar-home, .palette-box, .dock { display: none; }
  .questions { display: block; }
  article { margin-bottom: 10mm; }
  .prompt { margin-bottom: 6mm; }
}
</style>
