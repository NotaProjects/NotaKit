<script setup lang="ts">
import { shortcuts } from './keyboard/shortcuts'
import { computed, ref } from 'vue'
const version = import.meta.env.VITE_NOTAKIT_VERSION
const props = defineProps<{ symbols:boolean; single:boolean; numeric: boolean; mixed: boolean; expanded: boolean }>()
const section = ref('录入')
const guides = computed<Record<string, string[][]>>(() => props.symbols ? {
  录入: [
    ['无谱线', '点音符或变音记号直接插入。休止符跟随当前时值。'],
    ['符', '可选各时值休止符、力度、奏法、反复和谱号。'],
    ['定位', '点符号左右侧移动光标，或用方向键、Home 和 End。'],
    ['删除', '退格删左侧，Delete 删右侧。删除后可以撤销。'],
  ],
  快捷键: [['0', '插入休止符'], ['.', '插入附点'], ['X', '插入叉形音头'], [shortcuts.undo,'撤销'], [shortcuts.redo,'重做']],
} as Record<string, string[][]> : ({
  录入: [
    ...(props.single ? [['单线谱', '选时值后点叉形音符或休止符，打开铅笔也能点谱线录入。']] : [
    ['铅笔', '点五线谱空白处插入新音。对准休止符上下移动选择音高，点击后保留原时值，可继续录入。'],
    ['1–7', '按当前调输入简谱数字。G 大调和 E 小调中，1 是 G，6 是 E，7 是 F♯。'],
    ['C–B', '按音名输入，按调号自动升降。'],
    ['和弦输入', '点铅笔旁的和弦键，在同一拍叠音。可换音区和升降，再点已选的和弦音可移除。'],
    ]),
    ['X', '录入节奏音符，或把选中的音改成节奏音符，保留各自时值。'],
    ['[ 和 ]', '缩短或延长一档时值。录入时设置下一音，选中时修改当前音。'],
    ...(props.expanded && !props.single ? [['♯ ♭ ♮', '先选变音，再点音高。再按一次取消变音。']] : []),
    ...(props.mixed ? [['对照谱', '点击上下层切换键面，实体键的数字和字母用法不变。']] : []),
  ],
  选音: [
    ['单选', '点音符选中。关掉铅笔后，点空白处取消选择。'],
    ['多选', '横向拖过音符，或按住 ' + shortcuts.shift + ' 点另一端。'],
    ['逐个选择', '按住 ' + shortcuts.modifier + ' 点选。再点取消。'],
    ['声部', '反复点重叠音符可轮选声部。右键或长按音符可锁定声部，也可在「符 → 声部」切换。点谱面角落的锁定提示解除。'],
    [shortcuts.modifier + ' + ' + shortcuts.backspace, '连同时值删除选中的音符或休止符。'],
    ['整小节', '点小节线可换线型，或点「选中本小节」。'],
    ['点选首尾', '选范围记号后，依次点起音和结束音。'],
    ['时值', '改长会覆盖后音，余下的拍位补休止，跨小节自动加延音线。改短会补休止。用撤销找回原音。'],
  ],
  记号: [
    ['符号', props.expanded ? '点「符」打开力度、连音组和其他记号。' : '点工具栏的速度、奏法或反复图标直接选择，也可点「符」浏览全部分类。'],
    ...(props.expanded ? [['最近使用', '「符」右侧可直接打开常用分类。应用修改后更新顺序，固定的按钮保持原位。']] : []),
    ['留空与标注', '在「符 → 留空」添加空小节、清空本小节，或设置编号、圈选和书写空间。'],
    ['歌词', '选音后按 ' + shortcuts.command('L') + ' 或 F2 开始填词。已有歌词可直接点击。中文逐字填入，自动跳过休止符。空格跳一音，回车换段，Esc 退出。需要一音多字或一字多音时，从「符 → 常用」打开歌词面板。Tab 移到下一音或已有的下一段，Shift + Tab 返回。点 ＋ 增加段落。'],
    ['音符', '在「符 → 音符」选择和弦中的单音，修改符头或变音记号。'],
    ['连音组', '选一段音设比例。未满时选末音，开铅笔继续录入。已有下一音可点「补入连音组」。'],
    ['调号拍号', '点谱头修改。曲中变化从「符」插入。'],
    ['显示', '在「谱面设置 → 显示」切换谱式、调整宽度和线距，修改自动生效。'],
  ],
  快捷键: [
    ['1–7', '按简谱唱名输入，小调主音是 6'],
    ['C–B', '按音名输入'],
    ['X', '输入节奏音符'],
    ['[ 和 ]', '缩短、延长时值'],
    ['N / Esc', '开始录入 / 退出录入或返回上一级'],
    ['←  →', '左右选音，按住 ' + shortcuts.shift + ' 扩选'],
    [shortcuts.chord, '在选中音上叠加和弦音'],
    ['0  /  .', '输入休止符 / 切换附点'],
    [shortcuts.command('L') + ' 或 F2', '谱内填词'],
    ['F8', '定位拍数有误的小节，按住 ' + shortcuts.shift + ' 反向查找'],
    [shortcuts.undo, '撤销'],
    [shortcuts.redo, '重做'],
  ],
}))
</script>

<template>
  <section class="nk-help" aria-label="操作帮助">
    <div class="nk-switch-head">
      <button v-for="title in [...Object.keys(guides), '关于']" :key="title" type="button"
        :aria-pressed="section === title" @click="section = title">
        {{ title }}
      </button>
    </div>
    <div v-if="section === '关于'" class="about" tabindex="0">
      <header>
        <h2>
          NotaKit
          <sup>by <a href="https://github.com/VisoTC" target="_blank" rel="noopener noreferrer">VisoTC</a></sup>
          <code>{{ version }}</code>
        </h2>
        <p>
          简谱与五线谱编辑器
          <span>
            <a href="https://github.com/NotaProjects/NotaKit" target="_blank" rel="noopener noreferrer">GitHub</a>
            (<a href="https://www.apache.org/licenses/LICENSE-2.0" target="_blank" rel="noopener noreferrer">Apache-2.0</a>)
          </span>
        </p>
      </header>
      <dl>
        <div>
          <dt>特别致谢</dt>
          <dd>
            感谢 lodebar2026 和
            <a href="https://github.com/lodebar2026/dolce" target="_blank" rel="noopener noreferrer">Dolce</a>
            社区开源乐谱模型、排版与绘制代码。
          </dd>
        </div>
        <div>
          <dt>排版引擎</dt>
          <dd>
            NotaCore 排版部分源自 Dolce（<a href="https://github.com/lodebar2026/dolce/blob/440b96a0542c9819af878aa52d187f4aa4a96499/LICENSE" target="_blank" rel="noopener noreferrer"
              aria-label="Dolce 的 MIT 许可">MIT</a>）
          </dd>
        </div>
        <div>
          <dt>字体许可</dt>
          <dd>
            <a href="https://github.com/steinbergmedia/bravura/blob/master/LICENSE.txt" target="_blank" rel="noopener noreferrer">Bravura 系列</a>、<a
              href="https://github.com/googlefonts/tinos/blob/main/OFL.txt" target="_blank" rel="noopener noreferrer">Tinos</a>（OFL 1.1）
          </dd>
        </div>
      </dl>
    </div>
    <dl v-else :key="section" tabindex="0">
      <div v-for="[key, description] in guides[section]" :key="key">
        <dt>{{ key }}</dt>
        <dd>{{ description }}</dd>
      </div>
    </dl>
  </section>
</template>

<style scoped>
.nk-help {
  height: 100%;
  display: flex;
  flex-direction: column;
}
.nk-help .nk-switch-head {
  margin-left: 38px;
  padding-left: 0;
  overflow-x: auto;
  white-space: nowrap;
  scrollbar-width: none;
}
.nk-switch-head button {
  flex: none;
}
a {
  color: var(--nk-accent);
  text-underline-offset: 3px;
}
a:focus-visible {
  outline: 2px solid var(--nk-accent);
  outline-offset: 2px;
}
.about header {
  padding: 14px 12px;
  text-align: left;
  border-bottom: 1px solid var(--nk-line);
}
.about h2 {
  display: flex;
  flex-wrap: wrap;
  align-items: baseline;
  gap: 10px;
  margin: 0;
  font-size: 30px;
  line-height: 1.2;
  letter-spacing: -0.04em;
}
.about h2 sup {
  align-self: flex-start;
  margin-top: 4px;
  font-size: 13px;
  font-weight: 400;
  letter-spacing: normal;
  color: var(--nk-muted);
}
.about h2 code {
  font: 400 12px ui-monospace, monospace;
  letter-spacing: normal;
  color: var(--nk-muted);
}
.about p {
  display: flex;
  flex-wrap: wrap;
  gap: 4px 14px;
  margin: 4px 0 0;
  line-height: 20px;
  color: var(--nk-muted);
}
dl {
  margin: 0;
}
.nk-help > dl, .about {
  overflow: auto;
  scrollbar-width: thin;
  border-radius: 7px;
  background: var(--nk-surface);
  font-size: 13px;
}
dl:focus-visible, .about:focus-visible {
  outline: 2px solid var(--nk-accent);
}
dl div {
  display: grid;
  grid-template-columns: 7.2em 1fr;
  align-items: baseline;
  padding: 9px 12px;
  line-height: 20px;
}
dl div + div {
  border-top: 1px solid var(--nk-line);
}
dt {
  font-weight: 600;
}
dd {
  margin: 0;
  color: var(--nk-muted);
}
@container (max-width:430px) {
  .about header {
    padding-inline: 9px;
  }
  dl div {
    grid-template-columns: 7em 1fr;
    padding: 7px 9px;
  }
}
@container (max-width:560px) {
  .about div {
    grid-template-columns: 4.8em 1fr;
    line-height: 19px;
    padding-block: 6px;
  }
}
</style>
