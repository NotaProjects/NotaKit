import { describe, expect, it } from 'vitest'
import { playback_timeline, Session } from '@engine/nota_wasm'
import { createPlayer, timeAt, type PlaybackTimeline } from '../src/audio'
import { exportMIDI } from '../formats/midi'

const build = (source: string): PlaybackTimeline => JSON.parse(playback_timeline(source, false))

describe('演奏时间轴消费者', () => {
  it('各谱式、会话、结构化输入共享音高与演奏遍次', () => {
    const source = '[nota key=G,time=2/4] |: F#4 G4 | !toKey(Bb) Bb4/2 :|'
    const t = build(source)
    const doc = new Session(source, true)
    try {
      for (const view of ['staff', 'jianpu', 'mixed']) {
        doc.display(view)
        expect(JSON.parse(doc.playback())).toEqual(t)
        expect(JSON.parse(playback_timeline(doc.score(), true))).toEqual(t)
      }
      expect(t.notes.map(n => n.pitch)).toEqual([66, 67, 70, 66, 67, 70])
      expect(timeAt(t, { event: t.notes[0].event, occurrence: 2 })).toBe(t.bars[2].start)
      expect(timeAt(t, { bar: 2, occurrence: 2 })).toBe(t.notes.at(-1)!.start)
    } finally { doc.free() }
  })

  it('MIDI 编码保留速度变化、延音、打击乐通道和结尾休止', () => {
    const data = exportMIDI(build('[nota time=4/4] !tempo(120) C4 ~ C4 !tempo(60) X R'))
    const hex = Buffer.from(data).toString('hex')
    expect(hex).toContain('ff510307a120')
    expect(hex).toContain('8f00ff51030f4240')
    expect(hex.match(/903c/g)).toHaveLength(1)
    expect(hex).toContain('8f00803c0000994c')
    expect(hex.endsWith('8740894c008740ff2f00')).toBe(true)
  })

  it('按谱内位置定位不创建 AudioContext，换谱清除旧循环与播放位置', () => {
    const p = createPlayer()
    p.load(build('C4 | D4'))
    p.setLoop({ from: 0, to: 1 })
    p.seek({ bar: 2 })
    expect(p.state.cursor?.bar).toBe(2)
    p.load(build('!tempo(60) E4'))
    expect(p.state).toMatchObject({ duration: 1, loop: null, position: 0, status: 'stopped', cursor: null })
    p.dispose()
    expect(() => p.seek(0)).toThrow()
  })
})
