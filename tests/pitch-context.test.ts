import { ref, shallowRef, effectScope } from 'vue'
import { expect, onTestFinished, test } from 'vitest'
import { Editor } from '../src/core/edit'
import { pitchName } from '../src/core/pitch'
import { setPitch } from '../src/core/commands'
import { readSession, writeSource } from '../src/notation'
import { createPitchKeys } from '../src/editor/keyboard/pitchKeys'
import { locate, type Target } from '../src/editor/interaction/geometry'
import type { Hit } from '../src/engine/layout'

function open(source: string) {
  const e = new Editor(source)
  onTestFinished(() => e.dispose())
  return e
}

function keyboard(e: Editor) {
  const scope = effectScope()
  onTestFinished(() => scope.stop())
  return scope.run(() => createPitchKeys(shallowRef(e), ref(true), ref(true)))!
}

test('转调后的跨谱表音符在键盘、落点、试听和重开时使用同一个降 B', () => {
  const e = open('[nota key=G,time=4/4] !group(brace){!staff(u,treble){C5/1 | !toKey(Bb) !at(1/2){!toClef(alto)} C4/1} !staff(l,bass){C3/1 | D3/2 !onStaff(u){F4/2}}}')
  e.select(4)
  const key = keyboard(e)
  const pitch = key.fromKey('1')!
  expect(pitchName(pitch)).toBe('B♭3')
  expect(key.keys.value[0].pitch).toEqual(pitch)
  const hit: Hit = { el: 0, up: -1, id: { kind: 'system' }, ink: [0, 0, 500, 100], m: [1, 0, 0, 0, 1, 0] }
  const target = { id: e.note!.id, system: 0, numeric: false, x: 110 } as Target
  const pos = locate(e.score, [hit], [target], { x: 100, y: 25 } as DOMPoint)
  expect(pos?.pitch).toEqual(pitch)
  const note = e.note!.pitches[0].id!
  const change = setPitch(note, pos!.pitch)
  e.onPreview = () => {}
  expect(e.audition(note, change)).toBe(58)
  expect(e.apply(change, true)).toBe(true)
  expect(e.audition(note)).toBe(58)
  e.undo()
  expect(e.audition(note)).toBe(65)
  e.redo()
  const restored = open(writeSource(e.score))
  expect(pitchName(restored.score.notes[4].pitches[0])).toBe('B♭3')
})

test('空小节输入沿用同声部的前音并采用本小节调号', () => {
  const e = open('[nota key=G,time=4/4] !voice(a){C5/1 | !toKey(Bb) !empty} !voice(b){C2/1 | F2/1}')
  e.selectMeasure(e.score.timeline.bars[1].id, e.score.timeline.items[0].voice)
  e.letter(1)
  expect(pitchName(e.note!.pitches[0])).toBe('B♭4')
})

test('结构化编辑连续改音后，历史快照可在会话释放后独立写出', () => {
  const e = new Editor('[nota] C4 D4', false)
  let saved: Editor['score']
  try {
    e.select(0)
    const id = e.note!.pitches[0].id!
    e.apply(setPitch(id, { step: 'E', octave: 4, alter: 0 }), true)
    saved = e.score
    e.apply(setPitch(id, { step: 'F', octave: 4, alter: 0 }), true)
    expect(e.session.source()).toBe('[nota] F4 D4')
    e.undo()
    expect(e.session.source()).toBe('[nota] E4 D4')
    e.redo()
    expect(e.session.source()).toBe('[nota] F4 D4')
  } finally {
    e.dispose()
  }
  expect(writeSource(saved)).toBe('[nota] E4 D4')
})

test('改和弦中的单音后，选区、记号、时间轴和谱码与重新读取一致，旧谱保持不变', () => {
  const e = open('[nota time=1/4] <Fn4 A4> | <C4 E4>')
  e.select(0)
  const first = e.score
  const original = readSession(e.session)
  const id = e.note!.pitches[0].id!
  for (const alter of [1, 0]) {
    expect(e.apply(setPitch(id, { step: 'F', octave: 4, alter }), true)).toBe(true)
    expect(e.score).toEqual(readSession(e.session))
    expect(e.note!.pitches[0].natural).toBe(!alter)
    expect(e.score.timeline.bars[0].items[0].note).toBe(e.note)
    expect(e.score.timeline.byId.get(e.note!.id)?.note).toBe(e.note)
    expect(first).toEqual(original)
  }
  e.undo()
  expect(e.canRedo).toBe(true)
  e.apply(setPitch(id, { step: 'G', octave: 4, alter: 0 }), true)
  expect(e.canRedo).toBe(false)
  expect(e.score).toEqual(readSession(e.session))
})

test('拖动延音线终点会同步解除起点记号，撤销后恢复连音演奏', () => {
  const e = open('[nota time=1/4] C4 ~ | C4')
  e.select(1)
  expect(e.apply(setPitch(e.note!.pitches[0].id!, { step: 'D', octave: 4, alter: 0 }), true)).toBe(true)
  expect(e.score).toEqual(readSession(e.session))
  expect(e.score.notes[0].pitches[0].tie).toBeFalsy()
  expect(JSON.parse(e.session.playback()).notes).toHaveLength(2)
  e.undo()
  expect(e.score.notes[0].pitches[0].tie).toBe(true)
  expect(JSON.parse(e.session.playback()).notes).toHaveLength(1)
})

test('改动和弦最高音后，跨过休止和空小节的录入参照音只影响同一声部', () => {
  const e = open('[nota time=1/4] !voice(a){<C4 E4> | R | !empty | A3} !voice(b){E3 | R | !empty | C3}')
  e.select(0)
  const old = e.score
  const id = e.note!.pitches[1].id!
  e.apply(setPitch(id, { step: 'C', octave: 6, alter: 0 }), true)
  expect(e.score).toEqual(readSession(e.session))
  const { bars, items } = e.score.timeline
  const { voice } = items[0]
  expect(bars[2].signatures.references[voice]).not.toBe(old.timeline.bars[2].signatures.references[voice])
  e.selectMeasure(bars[2].id, voice)
  e.letter(1)
  expect(pitchName(e.note!.pitches[0])).toBe('C6')
})
