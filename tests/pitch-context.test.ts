import { ref, shallowRef, effectScope } from 'vue'
import { expect, onTestFinished, test } from 'vitest'
import { Editor } from '../src/core/edit'
import { pitchName } from '../src/core/pitch'
import { setPitch } from '../src/core/commands'
import { writeSource } from '../src/notation'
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
