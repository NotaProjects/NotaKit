<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { FileInput, FileMusic, FilePlus2, FolderOpen, History, MonitorDown, X } from '@lucide/vue'
import { shortcuts } from '@notakit/vue'
import { useStudio, type modes } from '../../composables/workspace'
import ModePicker from '../settings/ModePicker.vue'
import Examples from './Examples.vue'

const { scoreFile, message, notify } = useStudio()
const { recent, busy, restore } = scoreFile
const { state: recovery, remove } = scoreFile.recovery
const date = new Intl.DateTimeFormat('zh-CN', { month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit' })
async function discard() {
  const entry = recovery.value.latest
  if (!entry || !await scoreFile.confirmation.ask({
    title: '丢弃恢复记录？',
    message: '将删除「' + entry.title + '」的本机恢复记录。此操作无法撤销。',
    action: '丢弃记录',
  })) return
  // 等待确认期间，另一窗口可能已经写入新版本，只能丢弃用户看到的那一份。
  if (await remove(entry.id) && recovery.value.latest && recovery.value.latest.id !== entry.id) {
    notify('恢复记录已更新，已保留最新版本')
  }
}
const { files } = recent
const samples = ref<HTMLElement>()
function updateFade() {
  const list = samples.value!
  const remaining = list.scrollHeight - list.clientHeight - list.scrollTop
  list.style.setProperty('--fade', Math.min(48, Math.max(0, remaining)) + 'px')
}
onMounted(() => {
  const observer = new ResizeObserver(updateFade)
  observer.observe(samples.value!)
  observer.observe(samples.value!.firstElementChild!)
  onUnmounted(() => observer.disconnect())
})
defineProps<{ installable: boolean }>()
const emit = defineEmits<{
  install: []
  new: []; create: [mode: keyof typeof modes]; open: [handle?: FileSystemFileHandle]; import: []
}>()
</script>

<template>
  <main class="welcome" aria-label="欢迎页">
    <div class="start">
      <section>
        <h1>开始<button v-if="installable" @click="emit('install')"><MonitorDown />安装 Nota Studio</button></h1>
        <div class="commands">
          <button :disabled="busy" :title="shortcuts.command('N')" @click="emit('new')"><FilePlus2 />新建乐谱…<kbd>N</kbd></button>
          <button :disabled="busy" :title="shortcuts.command('O')" @click="emit('open')"><FolderOpen />打开乐谱…<kbd>O</kbd></button>
          <button :disabled="busy" :title="shortcuts.command('I')" @click="emit('import')"><FileInput />导入乐谱…<kbd>I</kbd></button>
        </div>
        <template v-if="recovery.latest">
          <h2>恢复上次修改</h2>
          <ul class="recovery">
            <li>
              <button :disabled="busy" :aria-label="'恢复 ' + recovery.latest.title" title="恢复为未保存的副本" @click="restore">
                <History /><span>{{ recovery.latest.title }}</span><small>{{ date.format(recovery.modified) }}</small>
              </button>
              <button aria-label="丢弃恢复记录" title="丢弃恢复记录" :disabled="busy" @click="discard"><X /></button>
            </li>
          </ul>
        </template>
        <h2>快速新建</h2>
        <ModePicker @select="emit('create', $event)" />
        <div class="heading">
          <h2>最近打开</h2>
          <button v-if="files.length" :disabled="busy" title="只清除记录，保留磁盘文件" @click="recent.clear">清空列表</button>
        </div>
        <ul v-if="files.length">
          <li v-for="(handle, i) in files" :key="i">
            <button :disabled="busy" :title="handle.name" @click="emit('open', handle)">
              <FileMusic /><span>{{ handle.name }}</span>
            </button>
            <button :aria-label="'从最近打开移除 ' + handle.name" :disabled="busy" title="从列表移除" @click="recent.remove(handle)"><X /></button>
          </li>
        </ul>
        <p v-else>{{ recent.supported ? '暂无最近打开的乐谱' : '当前浏览器不支持记住文件，请直接打开本地乐谱。' }}</p>
      </section>
      <section class="examples">
        <h2>示例乐谱</h2>
        <div ref="samples" class="samples scroll" @scroll="updateFade">
          <div><Examples /></div>
        </div>
      </section>
    </div>
    <div v-if="message" role="status" class="toast">{{ message }}</div>
  </main>
</template>

<style scoped>
.welcome { overflow: auto; padding: 54px 6vw; background: #1c222b }
.start {
  margin: auto; width: min(1024px, 100%); min-width: 0;
  display: grid; grid-template-columns: minmax(320px, 1fr) minmax(320px, 1.1fr); gap: clamp(40px, 7vw, 110px);
}
@media (min-width: 800px) {
  .welcome { overflow: hidden; padding-block: clamp(20px, 6vh, 54px) }
  .start { height: 100%; max-height: 760px; grid-template-rows: minmax(0, 1fr) }
  .start > section:first-child { overflow: auto; scrollbar-width: thin; margin-inline: -12px; padding-inline: 12px }
  .examples { display: flex; flex-direction: column; min-height: 0 }
  .examples h2 { flex: none }
  .samples {
    margin: -4px; padding: 4px; overscroll-behavior: contain;
    mask-image: linear-gradient(black calc(100% - var(--fade, 0px)), transparent);
  }
}
@media (max-width: 799px) {
  .start { grid-template-columns: minmax(0, 1fr); margin-block: 0 }
  .samples { overflow: visible }
}
.welcome :is(h1,h2) { margin: 0 0 14px; padding: 0; font-size: 17px; line-height: 26px; font-weight: 600 }
.welcome h1 { display: flex; align-items: center; justify-content: space-between }
.welcome h1 button { font-size: 13px; font-weight: 400; height: 26px; color: var(--accent) }
.commands { display: grid; margin: 0 -10px 30px }
.commands button { height: 38px; padding: 0 10px; gap: 12px; justify-content: flex-start; color: var(--accent); font-size: 15px }
.commands button > svg { width: 19px; height: 19px }
kbd { margin-left: auto; color: var(--muted); font: inherit; font-size: 13px }
.welcome .modes { margin: 0; gap: 8px }
.welcome :deep(.choice button) { height: 78px; flex-direction: column; gap: 7px; padding: 0; font-size: 13px; background: var(--surface) }
.welcome :deep(.choice button > svg) { color: var(--accent) }
.heading { display: flex; align-items: center; justify-content: space-between; margin: 30px 0 9px }
.welcome .heading h2 { margin: 0 }
.heading button, p { font-size: 13px; color: var(--muted) }
ul { margin: 0 -8px; padding: 0; list-style: none }
.recovery { margin-top: -8px; margin-bottom: 26px }
.recovery :is(span, svg) { color: var(--accent) }
.recovery small { margin-left: auto; color: var(--muted) }
li { display: flex; border-radius: 4px; align-items: center }
li:hover, li:focus-within { background: var(--control) }
li button:first-child { flex: 1; justify-content: start; gap: 10px; height: 35px }
li button:last-child { color: var(--muted); opacity: 0 }
li:hover button, li:focus-within button { opacity: 1 }
li svg { color: var(--muted) }
li span { overflow: hidden; text-overflow: ellipsis }
</style>
