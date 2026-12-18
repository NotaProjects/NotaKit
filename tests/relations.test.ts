import { expect, onTestFinished, test } from 'vitest'
import { Editor } from '../src/core/edit'
import { copyMusic, cutMusic, pasteMusic } from '../src/headless/commands/clipboard'
import { addMark } from '../src/notation/modify'

function open(source: string) {
  const editor = new Editor(source)
  onTestFinished(() => editor.dispose())
  return editor
}

test('跨小节延音只绑定所选和弦音，重复切换可撤销', () => {
  const ed = open('[nota time=1/4] <C4 E4> | <D4 E4>')
  ed.select(0)
  const [from, to] = ed.score.notes.map(n => n.pitches[1].id)
  const tie = () => ed.apply(addMark(ed.score, 0, 0, 'tie', ['1']), true)
  expect(tie()).toBe(true)
  expect(ed.score.snapshot.score.body.Music!.marks).toMatchObject([{ kind: { Tie: { from, to } } }])
  expect(JSON.parse(ed.session.playback()).notes).toHaveLength(3)
  expect(tie()).toBe(true)
  expect(ed.score.snapshot.score.body.Music!.marks).toHaveLength(0)
  ed.undo()
  expect(ed.score.snapshot.score.body.Music!.marks).toHaveLength(1)
})

test('剪切写入失败、异步期间切换选区均不删除，成功后按原选区一次撤销', async () => {
  const ed = open('C4 D4 E4')
  ed.select(0)
  const before = ed.session.score()
  await expect(cutMusic(() => ed, async () => { throw Error('写入失败') })).rejects.toThrow('写入失败')
  await expect(cutMusic(() => ed, async () => { ed.select(2) })).rejects.toThrow('选区')
  expect(ed.session.score()).toBe(before)
  expect(ed.score.snapshot.undo).toBe(false)
  await cutMusic(() => ed, async () => {})
  expect(ed.score.notes.map(n => n.pitches[0].step)).toEqual(['C', 'D'])
  ed.undo()
  expect(ed.session.score()).toBe(before)
})

test('整小节剪贴板粘贴后重建独立的歌词及连线引用，支持撤销重做', () => {
  const ed = open('!lyric("风"){C4 ~ C4} | D4')
  ed.pick([0, 1])
  const clip = copyMusic(ed)
  const original = ed.session.score()
  expect(clip.kind).toBe('measures')
  expect(pasteMusic(ed, clip)).toBe(true)
  const [a,b,c,d] = ed.score.notes
  expect(new Set([a.id,b.id,c.id,d.id]).size).toBe(4)
  const marks = ed.score.snapshot.score.body.Music!.marks
  expect(marks.some(m => m.kind.Tie?.from === c.pitches[0].id && m.kind.Tie?.to === d.pitches[0].id)).toBe(true)
  expect(marks.some(m => m.kind.Lyric?.start === c.id && m.kind.Lyric.end === d.id)).toBe(true)
  const after = ed.session.score()
  ed.undo()
  expect(ed.session.score()).toBe(original)
  ed.redo()
  expect(ed.session.score()).toBe(after)
})

test('同段续填绕过一字多音，延长线不能覆盖下一字，其他段独立', () => {
  const ed = open('!lyric("风"){C4 D4} !lyric("景") E4')
  const [a, b, c] = ed.score.notes.map(n => n.id)
  expect(JSON.parse(ed.session.lyric_targets(a, 1))).toEqual({ writable: [a,c], ends: [a,b] })
  expect(JSON.parse(ed.session.lyric_targets(a, 2)).writable).toEqual([a,b,c])
  expect(ed.apply(addMark(ed.score, 0, 2, 'lyric*', ['风']))).toBe(false)
  expect(ed.score.snapshot.undo).toBe(false)
  ed.select(1)
  expect(ed.edit({ lyrics: ['', '和'] })).toBe(true)
  expect(ed.score.notes[1].lyrics[1]).toBe('和')
})

test('跨小节复制按声部选中的完整总谱，不能遗漏其他声部', () => {
  const ed = open('[nota time=1/4] !voice(a){C5 | D5} !voice(b){C3 | D3}')
  ed.pick([0, 1, 2, 3])
  expect(copyMusic(ed)).toMatchObject({ kind: 'measures', measures: [{}, {}] })
  ed.pick([0, 1, 2])
  expect(() => copyMusic(ed)).toThrow('完整小节')
})
