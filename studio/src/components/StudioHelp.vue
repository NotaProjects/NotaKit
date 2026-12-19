<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import { shortcuts } from '@notakit/vue'

const { modifier, shift, backspace } = shortcuts
const shiftedCommand = (key: string) => modifier === '⌘' ? [shift, modifier, key] : [modifier, shift, key]
// 每一组按键同时按下，文字直接穿插在按键之间。
type Entry = (string | string[])[]
const groups: Record<string, Entry[]> = {
  录入与时值: [
    [['N'], '切换录入模式，', ['Esc'], '退出'],
    [['I'], '或', ['Insert'], '进入录入模式'],
    [['A–G'], '按音名输入，', ['1–7'], '按简谱数字输入'],
    [[shift, 'A–G'], '叠加和弦音'],
    [['0'], '输入休止符，', ['X'], '输入节奏音符'],
    [['['], '缩短时值，', [']'], '延长时值'],
    [['.'], '添加或去掉附点'],
  ],
  选音与音高: [
    [['←'], '选上一个音，', ['→'], '选下一个音'],
    ['按住', [shift], '点选或按', ['←'], ['→'], '连续扩选'],
    ['按住', [modifier], '单击可加选或取消'],
    ['五线谱按', ['↑'], ['↓'], '升降半音'],
    ['简谱按', ['↑'], ['↓'], '升降八度'],
    [[modifier, '↑'], '升八度，', [modifier, '↓'], '降八度'],
    [['Esc'], '退出和弦输入或取消选区'],
  ],
  歌词与填词: [
    ['选音后按', [modifier, 'L'], '或', ['F2'], '开始谱内填词'],
    [['Tab'], '或', ['空格'], '到下一音'],
    [[shift, 'Tab'], '或', [shift, '空格'], '回到上一音'],
    [['Enter'], '或', ['↓'], '到下一段，', ['↑'], '回上一段'],
    [['Esc'], '结束填词，回到谱面'],
  ],
  编辑与撤销: [
    [[modifier, 'C'], '复制音符或小节'],
    [[modifier, 'V'], '粘贴到选区后面'],
    [['Delete'], '或', [backspace], '删除选中内容'],
    [[modifier, backspace], '连同时值删除选中的音符或休止符'],
    [[modifier, 'Z'], '撤销'],
    [shiftedCommand('Z'), '或', [modifier, 'Y'], '重做'],
  ],
  播放与定位: [
    [['空格'], '从选中处播放、暂停或继续'],
    [[shift, '空格'], '从头播放'],
    [[modifier, 'G'], '定位小节'],
    [['F8'], '查找下一处拍数问题'],
    [[shift, 'F8'], '返回上一处拍数问题'],
  ],
  文件: [
    [[modifier, 'N'], '新建，', [modifier, 'O'], '打开，', [modifier, 'I'], '导入'],
    ['欢迎页可直接按', ['N'], '新建，', ['O'], '打开，', ['I'], '导入'],
    ['粘贴谱码后按', [modifier, 'Enter'], '确认导入'],
    [[modifier, 'S'], '保存，', shiftedCommand('S'), '另存为'],
    [[modifier, 'P'], '打印'],
  ],
  视图与面板: [
    [['F9'], '切换专注模式'],
    [['Ctrl'], '加滚轮缩放谱面'],
    ['聚焦分隔线后按', ['←'], ['→'], '调整侧栏宽度'],
    ['聚焦浮窗标题栏后按方向键移动，按住', [shift], '加速'],
  ],
  菜单: [
    ['聚焦菜单标题后按', ['↓'], '展开'],
    [['←'], ['→'], '切换菜单，', ['↑'], ['↓'], '选择菜单项'],
    [['Home'], '跳到首项，', ['End'], '跳到末项'],
    [['Enter'], '执行，', ['Esc'], '关闭菜单'],
  ],
}
const query = ref('')
const list = ref<HTMLElement>()
function normalize(text: string) {
  return text.toLowerCase().replace(/[+\s]/g, '')
    .replace(/command|cmd|control|⌘/g, 'ctrl').replace(/⇧/g, 'shift').replace(/shiftctrl/g, 'ctrlshift')
    .replace(/⌫|退格/g, 'backspace').replace(/回车|↵/g, 'enter').replace(/空格/g, 'space')
}
const matches = computed(() => {
  const search = normalize(query.value)
  return Object.entries(groups).map(([name, entries]) => ({
    name, entries: entries.filter(entry => normalize(name + entry.flat().join('')).includes(search)),
  })).filter(group => group.entries.length)
})
watch(query, () => list.value?.scrollTo(0, 0))
</script>

<template>
  <div class="guide">
    <input type="search" v-model="query" aria-label="搜索快捷键" placeholder="搜索操作或快捷键" />
    <div ref="list" class="results" tabindex="0" role="region" aria-label="快捷键列表">
      <p v-if="!matches.length" role="status">没有匹配的快捷键</p>
      <section v-for="{ entries, name } in matches" :key="name">
        <h3>{{ name }}</h3>
        <div v-for="(entry, i) in entries" :key="i" class="shortcut">
          <template v-for="(part, j) in entry" :key="j">
            <template v-if="typeof part === 'string'">{{ part }}</template>
            <span v-else class="keys"><kbd v-for="key in part" :key="key">{{ key }}</kbd></span>
          </template>
        </div>
      </section>
    </div>
  </div>
</template>

<style scoped>
.guide { display: flex; flex-direction: column; min-height: 0 }
.guide input { flex: none; margin: 14px 18px }
.results { overflow: auto; overscroll-behavior: contain; padding: 0 18px 4px; scrollbar-width: thin;
  display: grid; grid-template-columns: repeat(auto-fit, minmax(min(300px, 100%), 1fr)); align-content: start; gap: 18px 24px }
.guide h3 { margin: 0 0 6px; padding: 0 10px; height: 30px; color: var(--accent); border: none; border-radius: 4px }
.shortcut { line-height: 31px; font-size: 13px }
.keys { display: inline-flex; gap: 3px; margin: 0 4px; vertical-align: middle }
kbd { font-weight: 500; font-family: inherit; font-size: 13px; line-height: 20px; min-width: 22px;
  padding: 0 5px; text-align: center; color: var(--text); background: var(--control); border: 1px solid var(--border); border-radius: 4px }
p { grid-column: 1 / -1; margin: 20px 0; text-align: center; color: var(--muted) }
</style>
