import assert from 'node:assert/strict'
import test from 'node:test'
import { createEditor, SourceError } from '../.generated/editor/node.js'

test('不挂载视图的编辑会话可选音、替换、撤销、重做并从草稿恢复', async t => {
  const editor = await createEditor('[nota time=2/4] C4 D4 | E4 F4')
  t.after(() => editor.dispose())
  const before = editor.getScore()
  editor.select(1)
  editor.writePitch({ step: 'F', octave: 4, alter: 1 })
  assert.deepEqual(editor.getPlaybackTimeline().notes.map(n => n.pitch), [60, 66, 64, 65])
  const changed = editor.getScore()
  const draft = editor.draft()
  editor.undo()
  assert.deepEqual(editor.getScore(), before)
  editor.redo()
  assert.deepEqual(editor.getScore(), changed)
  editor.load('B3')
  assert.equal(editor.canUndo, false)
  editor.restore(draft)
  assert.deepEqual(editor.getScore(), changed)
  const second = await createEditor(changed)
  t.after(() => second.dispose())
  second.selectMeasure(0)
  assert.deepEqual(second.selection, [0, 1])
  second.remove('rest')
  assert.deepEqual(second.getPlaybackTimeline().notes.map(n => n.pitch), [64, 65])
  assert.deepEqual(editor.getScore(), changed)
})

test('载入失败保留当前内容与历史，释放后拒绝复用', async () => {
  const editor = await createEditor('C4')
  try {
    editor.select(0)
    editor.setDuration('half')
    assert.throws(() => editor.load('C4 !unknown('), SourceError)
    assert.equal(editor.canUndo, true)
    assert.equal(editor.getSource(), 'C4/2')
  } finally {
    editor.dispose()
  }
  assert.throws(() => editor.getSource(), /释放/)
})

test('切换独立符号和乐谱后，选区能力与录入使用新谱的上下文', async t => {
  const editor = await createEditor('!symbol(presto)')
  t.after(() => editor.dispose())
  assert.equal(editor.capabilities, undefined)
  assert.equal(editor.getTuplets().existing, undefined)
  assert.equal(editor.setTuplet(3, 2), false)
  editor.load('[nota key=G] C4')
  editor.select(0)
  editor.writeDegree(7)
  assert.equal(editor.getPlaybackTimeline().notes[0].pitch, 66)
})
