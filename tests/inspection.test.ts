import { expect, onTestFinished, test, vi } from 'vitest'
import { computed, effectScope, nextTick, ref } from 'vue'
import { createCommands } from '../src/editor/commands/commands'
import { createPitchKeys } from '../src/editor/keyboard/pitchKeys'
import { useSource } from '../src/editor/useSource'

function open(text: string) {
  const scope = effectScope()
  onTestFinished(() => scope.stop())
  return scope.run(() => {
    const source = useSource({}, () => {}, () => {}, () => {})
    source.load(text)
    const pitches = createPitchKeys(source.editor, source.numeric, computed(() => false))
    const ctx = { ...source, pitches, zoom: ref(100), width: ref(480) }
    return { ...source, commands: createCommands(() => ctx) }
  })!
}

test('检查器按本小节拍号和实际时值定位，跨小节多选保留各音属性', () => {
  const { commands: c } = open('[nota time=2/4] C4/8 D4/8 E4 | !toTime(3/8) F4/8 G4/8 A4/8')
  c.select(1)
  expect(c.state.beat).toEqual({ number: 1, numerator: 1, denominator: 2, unit: 4 })
  c.selectNotes([2, 4], 4)
  expect(c.state.beat).toEqual({ number: 2, numerator: 0, denominator: 1, unit: 8 })
  expect(c.state.selectedNotes.map(n => n.duration)).toEqual(['quarter', 'eighth'])
  expect(c.state.beatIssues).toHaveLength(0)
})

test('文档通知忽略选音和缩放，批量编辑及撤销各触发一次，可取消监听', async () => {
  const { commands: c, editor } = open('[nota time=2/4] C4 D4 | E4')
  const listener = vi.fn()
  const stop = c.onDocumentChange(listener)
  c.selectNotes([0, 1])
  c.setZoom(130)
  await nextTick()
  expect(listener).not.toHaveBeenCalled()
  c.setNotehead('diamond')
  await nextTick()
  expect(c.state.selectedPitches.map(p => p.head)).toEqual(['diamond', 'diamond'])
  expect(listener).toHaveBeenCalledTimes(1)
  editor.value.undo()
  await nextTick()
  expect(listener).toHaveBeenCalledTimes(2)
  stop()
  editor.value.redo()
  await nextTick()
  expect(listener).toHaveBeenCalledTimes(2)
})
