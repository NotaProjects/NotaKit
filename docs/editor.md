# @notakit/editor 无框架编辑会话

需要在 Node.js 批量改谱、在 Web Worker 处理编辑命令或自制界面时，可独立使用这个本地包。它自带 Rust 的 WASM 绑定，不依赖 Vue、DOM、字体、音频或文件转换包。使用 [Vue 组件](vue.md) 时直接用 `useNotaEditor()`，无需另装或再开一个会话。只需解析、校验、渲染或生成演奏时间轴时，见 [@notakit/core](core.md)。

在仓库根目录运行 `pnpm engine` 和 `pnpm pack:editor`，在接入项目执行 `pnpm add ./notakit-editor-<实际版本>.tgz`。包位于 `.generated/`，未加入正式版下载清单。Node.js 使用 ESM，浏览器使用支持静态资源导入的构建器（如 Vite）。两个入口都通过异步工厂初始化，之后编辑命令同步执行，剪切需要等待宿主写入。

```js
import { createEditor } from '@notakit/editor'

const editor = await createEditor('[nota time=2/4] C4 D4 | E4 F4')
try {
  editor.select(1)
  editor.writePitch({ step: 'F', octave: 4, alter: 1 })
  console.log(editor.getPlaybackTimeline().notes.map(n => n.pitch)) // [60, 66, 64, 65]
  editor.undo()
  editor.redo()
  console.log(editor.getSource())
} finally {
  editor.dispose()
}
```

## 输入和选择

- `createEditor(input, options)` 可以省略输入来新建空谱。传入 NotaScript 文本时默认 `textOnly: true`，提交须能无损回写谱码。传入 NotaScore 对象时默认 `textOnly: false`，保存时用 `getScore()` 或 `getScoreJSON()` 保留结构。
- `select(index, extend?, tone?)` 和 `selection` 使用从 0 开始的事件序号，传 `-1` 清除选择。传 `true` 扩选，第三个参数是和弦内单音 ID。`selectMeasure(bar)` 使用从 0 开始的小节序号。跨编辑保留目标时使用稳定 ID，可调用 `selectTarget(eventId, measureId?)` 重新定位。
- `writeLetter('F')` 和 `writeDegree(7)` 按上下文选音区，第二个参数为 `true` 时向和弦加音。指定绝对音高用 `writePitch`。可用 `setEntry(true)` 进入录入模式，`setDuration('quarter', true)` 选择附点四分音符。选中已有事件时可直接改音，`remove('rest')` 删除选音并补休止。
- 使用 `continuousEntry: 'overwrite'` 可按 Studio 的方式连续录入。固定拍号下覆盖同声部的拍位，跨小节自动拆分，余下的半截后音改为休止。撤销一次即可恢复原谱。
- 创建时开启 `continuousEntry: true` 后，录入遇到已有音时检查 `pendingEntry`。让用户选定处理方式后调用 `resolveEntry('insert' | 'replace' | 'cancel')`。查看 `notice` 了解最近的操作提示。
- `capabilities` 给出当前选择的限制原因，独立符号模式没有音乐选区。连音组的 `remaining` 是精确分数。操作会再次校验，切换选区后重新读取能力。

## 剪贴板和生命周期

`copyMusic()` 返回谱内片段，`pasteMusic(clip)` 粘贴到所选事件或小节之后。剪切使用 `await editor.cutMusic(write)`，由宿主提供返回 Promise 的写入函数，例如 `clip => navigator.clipboard.writeText(JSON.stringify(clip))`。写入失败或等待过程中乐谱、选区失效时抛错并保留原内容。宿主负责提示和限定粘贴范围，片段不能当作整谱文件交换。

`load(source)` 载入谱码，`replaceScore(score)` 载入结构化乐谱。用 `draft()` 和 `restore(data)` 暂存和恢复编辑草稿。乐谱文件应使用谱码或 NotaScore。会话持有 WASM 资源，结束时调用 `dispose()`，释放后不能继续操作。
