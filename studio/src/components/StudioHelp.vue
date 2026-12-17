<script setup lang="ts">
import { shortcuts } from '@notakit/vue'

const groups = {
  录入: [
    ['进入 / 退出录入', 'N / Esc'],
    ['音名 / 简谱数字', 'A–G / 1–7'],
    ['叠加和弦音', shortcuts.chord],
    ['休止符 / 节奏音符', '0 / X'],
    ['缩短 / 延长时值', '[ / ]'],
  ],
  选音与编辑: [
    ['上一个 / 下一个音', '← / →'],
    ['连续扩选', shortcuts.shifted('← / →')],
    ['逐个加选或取消', shortcuts.command('单击')],
    ['撤销', shortcuts.undo],
    ['重做', shortcuts.redo],
  ],
  播放与定位: [
    ['播放 / 暂停', '空格'],
    ['从选中处播放', shortcuts.shifted('空格')],
    ['定位小节', shortcuts.command('G')],
    ['下一处拍数问题', 'F8'],
    ['切换专注模式', 'F9'],
  ],
}
</script>

<template>
  <div class="guide">
    <section v-for="(entries, name) in groups" :key="name">
      <h3>{{ name }}</h3>
      <div v-for="[label, keys] in entries" :key="label" class="shortcut">
        {{ label }}<kbd>{{ keys }}</kbd>
      </div>
    </section>
    <section>
      <h3>工作区</h3>
      <p>先选音或拖选一段，再点左侧符号。右侧属性可修改和弦内音或批量调整选区。</p>
      <p>点小节线，在右侧「本节后」选择换行或分页。选中行末标记后按 Delete 或退格键删除。</p>
      <p>在「排版 → 页面设置」切换谱式。底栏可开启录入试听，或展开键盘与歌词。</p>
      <p>{{ shortcuts.command('N') }} 新建，{{ shortcuts.command('O') }} 打开，{{ shortcuts.command('I') }} 导入。欢迎页可直接按 N、O、I。</p>
      <p>{{ shortcuts.command('S') }} 保存，{{ shortcuts.command('S', true) }} 另存为，{{ shortcuts.command('P') }} 打印。首次保存会打开「另存为」。</p>
    </section>
  </div>
</template>

<style scoped>
.guide { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(280px, 100%), 1fr)); gap: 18px 30px; padding: 16px 20px 4px }
h3 { color: var(--accent); font-size: 14px; padding-bottom: 6px; border-bottom: 1px solid var(--border); margin-bottom: 6px }
.shortcut { display: flex; align-items: center; justify-content: space-between; gap: 6px; min-height: 30px }
kbd { font-family: inherit; font-size: 13px; padding: 1px 6px; border: 1px solid var(--border); border-radius: 4px; background: var(--control) }
p { margin: 10px 0 0; color: var(--muted); line-height: 1.55 }
</style>
