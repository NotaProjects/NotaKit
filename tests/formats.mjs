import test from 'node:test'
import assert from 'node:assert/strict'
import { zipSync, strToU8 } from 'fflate'
import * as f from '../.generated/formats/index.js'

function ok(result) {
  assert.equal(result.ok, true, JSON.stringify(result.errors))
  assert.deepEqual(result.errors, [])
  return result.data
}
const melody = 'X:1\nT:春 & 秋\nM:4/4\nL:1/4\nK:G\n|: G A B c | (3d/2e/2f/2 g2 z :|\nw:春 风 * 来 啦'
test('NotaScore v1 文件能独立往返并用于其他转换器，不接受未知版本', () => {
  const score = ok(f.importABC(melody))
  const text = ok(f.exportNotaScore(score))
  const file = JSON.parse(text)
  assert.equal(file.format, 'NotaScore')
  assert.equal(file.version, 1)
  const decoded = ok(f.importNotaScore(strToU8(text)))
  assert.deepEqual(decoded, JSON.parse(JSON.stringify(score)))
  assert.match(ok(f.exportMusicXML(decoded)), /score-partwise/)
  const future = f.importNotaScore(JSON.stringify({ ...file, version: 2 }))
  assert.equal(future.ok, false)
  assert.equal(future.errors[0].code, 'unsupported')
  assert.equal(f.importNotaScore(JSON.stringify({ ...file, body: {} })).ok, false)
  assert.equal(f.importNotaScore('{').ok, false)
})
test('原始 JSON 交给 Core 时保留超出 JS 安全范围的整数', () => {
  const raw = JSON.stringify(ok(f.importABC(melody))).replace('"id":1,', '"id":9007199254740993,')
  const text = ok(f.exportNotaScore(raw))
  assert.match(ok(f.importNotaScore(text, { raw: true })), /"id":9007199254740993,/)
})
for (const format of ['ABC', 'Fanqie', 'JPWABC', 'MusicXML', 'MXL']) {
  test(format + ' 往返保留实际音高、三连音、歌词和反复', () => {
    const score = ok(f.importABC(melody))
    const file = ok(f['export' + format](score))
    const back = ok(f['import' + format](format === 'JPWABC' ? f.encodeJPWABC(file) : file))
    assert.equal(back.title, score.title)
    const m = back.body.Music
    assert.equal(m.key, 'G')
    assert.deepEqual(
      m.boundaries.map((b) => b.line.Repeat?.start ?? b.line),
      [true, 'Single', false],
    )
    const [group, long, rest] = Object.values(m.measures[1].voices)[0]
    assert.equal(group.Tuplet.actual, 3)
    assert.equal(group.Tuplet.normal, 2)
    assert.deepEqual(group.Tuplet.children[2].Event.kind.Chord[0].pitch, { step: 'F', alter: 1, octave: 5 })
    assert.equal(long.Event.duration.unit, 2)
    assert.equal(rest.Event.kind, 'Rest')
    assert.deepEqual(
      m.marks.map((mark) => mark.kind.Lyric.text),
      ['春', '风', '来', '啦'],
    )
  })
}
test('番茄按曲行对词，低音、升降、附点及多声部保持独立', () => {
  const m = ok(f.importFanqie('V:1.0\nD:bB\nP:3/4\nQ1:1 2/. 3// 4# |\nC:天@蓝\nQ2:1,-- ||')).body.Music
  assert.equal(m.parts.length, 2)
  const [top, bottom] = Object.values(m.measures[0].voices)
  assert.deepEqual(top[0].Event.kind.Chord[0].pitch, { step: 'B', alter: -1, octave: 3 })
  assert.deepEqual(top[1].Event.duration, { unit: 8, dots: 1 })
  assert.equal(bottom[0].Event.kind.Chord[0].pitch.octave, 2)
  assert.equal(m.marks[1].kind.Lyric.start, top[2].Event.id)
})
test('JP-Word 读取 UTF-16LE，按指定小节和音节对位，保留和弦内音', () => {
  const data = f.encodeJPWABC(
    '.Title\r\nTitle = {练习}\r\nKeyAndMeters = {1=C,2/4}\r\n.Voice\r\n[135] 2 | 3_ 4_ 5 |]\r\n.Words\r\nW1@2,1:/{两个}字',
  )
  assert.deepEqual([...data.slice(0, 2)], [255, 254])
  const score = ok(f.importJPWABC(data))
  const m = score.body.Music
  assert.equal(Object.values(m.measures[0].voices)[0][0].Event.kind.Chord.length, 3)
  assert.equal(m.marks[0].kind.Lyric.start, Object.values(m.measures[1].voices)[0][1].Event.id)
  const blocked = f.exportFanqie(score)
  assert.equal(blocked.data, null)
  assert.equal(blocked.errors[0].code, 'unsupported')
  assert.equal(blocked.errors[0].measure, 1)
})
test('JP-Word 合唱按源文件的小节编号分段对词，换行后回到同一谱表', () => {
  const score = ok(
    f.importJPWABC(
      [
        '.Title',
        'KeyAndMeters = {1=C,2/4}',
        '.Voice',
        '{Voices}',
        '[高声部] 1g 2g | $(True)',
        '[低声部] 5d 6d | $(True)',
        '{/Voices}',
        '{Voices}',
        '[高声部] 3g 4g |]',
        '[低声部] 7d 1 |]',
        '{/Voices}',
        '.Words',
        'W1@1,1:春/，',
        'W1@2,1:和声',
        'W1@3,1:又来。',
      ].join('\n'),
    ),
  )
  for (const {
    body: { Music: m },
  } of [score, ok(f.importJPWABC(ok(f.exportJPWABC(score))))]) {
    assert.equal(m.measures.length, 2)
    assert.equal(m.boundaries[1].flow, 'Line')
    assert.deepEqual(
      m.parts[0].staves.map((st) => st.name),
      ['高声部', '低声部'],
    )
    assert.deepEqual(
      m.staff_groups.map((g) => g.staves),
      [m.parts[0].staves.map((st) => st.id)],
    )
    const [hi, lo] = m.parts[0].voices
    const text = new Map(m.marks.map(({ kind: { Lyric: l } }) => [l.start, l.text]))
    const verse = (v) => m.measures.flatMap((bar) => bar.voices[v.id].map((n) => text.get(n.Event.id)))
    assert.deepEqual(verse(hi), ['春，', undefined, '又', '来。'])
    assert.deepEqual(verse(lo), ['和', '声', undefined, undefined])
    assert.equal(m.measures[0].voices[hi.id][0].Event.kind.Chord[0].pitch.octave, 5)
    assert.equal(m.measures[0].voices[lo.id][0].Event.kind.Chord[0].pitch.octave, 3)
  }
})

test('JP-Word 钢琴左右手保留低音谱号、和弦内音与跨谱表的文字锚点', () => {
  const result = f.importJPWABC(
    [
      '.Title',
      'SubTitle = {练习}',
      'Composer = {作者}',
      'Tempo = {72}',
      'KeyAndMeters = {1=C,2/4}',
      '.Voice.RH',
      '[1g3g] 5 |]',
      '.Voice.LH',
      '[1d5d] 3d |]',
      '.Attachments',
      'Text@2,2(1.0,-2.0) = AttachText1, 轻柔,{1.0,1.0}',
    ].join('\n'),
  )
  const score = ok(result)
  assert.ok(result.warnings.some((w) => w.message.includes('坐标')))
  for (const s of [score, ok(f.importJPWABC(f.encodeJPWABC(ok(f.exportJPWABC(score)))))]) {
    assert.equal(s.subtitle, '练习')
    assert.equal(s.composer, '作者')
    const m = s.body.Music
    assert.deepEqual(
      m.parts[0].staves.map((st) => [st.name, st.clef]),
      [
        ['RH', 'Treble'],
        ['LH', 'Bass'],
      ],
    )
    const [rh, lh] = m.parts[0].voices.map((v) => m.measures[0].voices[v.id])
    assert.deepEqual(
      [rh, lh].map((seq) => seq[0].Event.kind.Chord.map((n) => n.pitch.octave)),
      [
        [5, 5],
        [3, 3],
      ],
    )
    const points = m.marks.map((k) => k.kind.Point)
    assert.ok(points.some((p) => p.name === 'tempo' && p.args[0] === '72'))
    assert.ok(
      points.some(
        (p) =>
          p.name === 'text' &&
          p.args[0] === '轻柔' &&
          p.anchor.Before === lh[1].Event.id &&
          p.scope.Voice === m.parts[0].voices[1].id,
      ),
    )
  }
})

test('JP-Word 保留速度拍单位、表情、前倚音、曲中变速和延长号', () => {
  const score = ok(
    f.importJPWABC(
      '.Title\nKeyAndMeters = {1=C,2/4}\nExpression = {J_=126} 轻快\n.Voice\n{7d}(1 2) | {1=G} {J=92} {Fermata}1- |]',
    ),
  )
  for (const {
    body: { Music: m },
  } of [score, ok(f.importJPWABC(ok(f.exportJPWABC(score))))]) {
    const [a, b] = m.measures.map((bar) => Object.values(bar.voices)[0][0].Event)
    assert.deepEqual(a.before[0].kind.Chord[0].pitch, { step: 'B', alter: 0, octave: 3 })
    assert.equal(m.measures[1].key, 'G')
    const points = m.marks.flatMap((k) => k.kind.Point ?? [])
    const at = (event, name) => points.find((p) => p.name === name && p.anchor.Before === event.id)?.args
    assert.deepEqual(at(a, 'tempo'), ['126', 'unit=8'])
    assert.deepEqual(at(a, 'text'), ['轻快'])
    assert.deepEqual(at(b, 'tempo'), ['92'])
    assert.deepEqual(at(b, 'fermata'), [])
  }
})

test('ABC 同小节临时记号、附点节奏、和弦与跨小节延音', () => {
  const a = ok(f.importABC('K:G\n=F>F [CEG]2 G2- | G2 F2 |]'))
  const b = ok(f.importABC(ok(f.exportABC(a))))
  const m = b.body.Music
  const [first, second] = m.measures.map((bar) => Object.values(bar.voices)[0])
  assert.equal(first[0].Event.duration.dots, 1)
  assert.equal(first[1].Event.kind.Chord[0].pitch.alter, 0)
  assert.equal(second[1].Event.kind.Chord[0].pitch.alter, 1)
  assert.equal(first[2].Event.kind.Chord.length, 3)
  assert.equal(m.marks[0].kind.Tie.to, second[0].Event.kind.Chord[0].id)
})
const xml =
  '<score-partwise><part-list><score-part id="P1"><part-name>Piano</part-name></score-part></part-list><part id="P1"><measure number="1">' +
  '<attributes><divisions>4</divisions><staves>2</staves><clef number="2"><sign>F</sign><line>4</line></clef></attributes>' +
  '<note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice></note>' +
  '<note><chord/><pitch><step>E</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice></note>' +
  '<backup><duration>4</duration></backup><forward><duration>2</duration><voice>2</voice><staff>2</staff></forward>' +
  '<note print-object="no"><rest/><duration>2</duration><voice>2</voice><staff>2</staff></note>' +
  '</measure><measure number="2"><attributes><divisions>8</divisions></attributes><note><rest/><duration>8</duration></note></measure></part></score-partwise>'
test('MusicXML 可变 divisions、和音、双谱表、声部回退、时间空隙与隐藏休止', () => {
  const a = ok(f.importMusicXML(xml))
  const m = ok(f.importMusicXML(ok(f.exportMusicXML(a)))).body.Music
  const [upper, lower] = Object.values(m.measures[0].voices)
  assert.equal(upper[0].Event.kind.Chord.length, 2)
  assert.equal(m.parts[0].staves[1].clef, 'Bass')
  assert.equal(lower[0].Event.kind, 'Skip')
  assert.equal(lower[1].Event.kind, 'Rest')
  assert.equal(lower[1].Event.hidden, true)
  assert.equal(Object.values(m.measures[1].voices)[0][0].Event.duration.unit, 4)
})
test('MXL 容器以 rootfile 定位主谱，不依赖条目顺序', () => {
  const data = zipSync({
    'ignore.xml': strToU8('<ignore/>'),
    'music/a.xml': strToU8(xml),
    'META-INF/container.xml': strToU8(
      '<container><rootfiles><rootfile full-path="music/a.xml"/></rootfiles></container>',
    ),
  })
  assert.equal(ok(f.importMXL(data)).body.Music.parts[0].name, 'Piano')
  assert.equal(f.importMXL(new Uint8Array([1])).errors[0].code, 'invalid-archive')
})
test('失败返回位置、已产生的警告和空数据，不暴露半首乐谱', () => {
  const result = f.importABC('K:C\n!unknown!C D | E ?')
  assert.equal(result.data, null)
  assert.equal(result.warnings[0].severity, 'warning')
  assert.equal(result.errors[0].severity, 'error')
  assert.equal(result.errors[0].measure, 2)
  assert.equal(result.errors[0].line, 2)
  assert.equal(f.importMusicXML('<bad>').errors[0].code, 'invalid-xml')
  assert.equal(f.importMusicXML(xml.replace('<staves>', '<transpose/><staves>')).errors[0].code, 'unsupported')
  assert.equal(f.importABC('X:1\nK:C\nC\nX:2\nK:F\nF').ok, false)
})

test('ABC 长音转成 JP-Word 时保留连续延音与总时值', () => {
  const score = ok(f.importABC('M:4/1\nL:1/1\nK:D\nA4 |]'))
  const back = ok(f.importJPWABC(ok(f.exportJPWABC(score)))).body.Music
  const events = Object.values(back.measures[0].voices)[0].map((n) => n.Event)
  assert.deepEqual(
    events.map((e) => e.duration.unit),
    [1, 1, 1, 1],
  )
  assert.deepEqual(
    back.marks.map((m) => m.kind.Tie),
    events.slice(1).map((e, i) => ({
      from: events[i].kind.Chord[0].id,
      to: e.kind.Chord[0].id,
    })),
  )
})

test('番茄分组中的临时声部、后倚音和多段歌词往返后仍在同一小节', () => {
  const a = ok(
    f.importFanqie('# 曲首\nD:C\nP:2/4\nQ: 1 2 |\nQ1: {dsb 3 - } 4[h5] 6 ||\nC1: 春风\nC1: 秋雨\nQ2: 1, - ||'),
  )
  for (const s of [a, ok(f.importFanqie(ok(f.exportFanqie(a))))]) {
    const m = s.body.Music
    assert.deepEqual(
      m.measures.map((bar) => Object.keys(bar.voices).length),
      [1, 3],
    )
    const note = Object.values(m.measures[1].voices)[0][0].Event
    assert.equal(note.after[0].kind.Chord[0].pitch.step, 'G')
    assert.deepEqual(
      m.marks.filter((m) => m.kind.Lyric?.start === note.id).map((m) => m.kind.Lyric.text),
      ['春', '秋'],
    )
  }
})

test('MusicXML 八度谱号按实际音高导入，同调号不同调式给出警告', () => {
  const part = (id, mode) =>
    '<part id="' +
    id +
    '"><measure number="1"><attributes><key><fifths>0</fifths><mode>' +
    mode +
    '</mode></key><clef><sign>G</sign><line>2</line><clef-octave-change>-1</clef-octave-change></clef></attributes><note><pitch><step>A</step><octave>3</octave></pitch><duration>1</duration></note></measure></part>'
  const result = f.importMusicXML(
    '<score-partwise>' + part('a', 'minor') + part('b', 'major') + '</score-partwise>',
  )
  const m = ok(result).body.Music
  assert.equal(m.key, 'Am')
  assert.equal(result.warnings.length, 2)
  for (const seq of Object.values(m.measures[0].voices)) assert.equal(seq[0].Event.kind.Chord[0].pitch.octave, 3)
})

test('番茄首次导入按休止与拖腔分配空位，跨行连线与前后倚音落在原音符', () => {
  const score = ok(f.importFanqie('D:C\nP:2/4\nQ: (1[2]&mf 2 | 3 0 |\nC: 春@@@\nQ: 4) 5[h6] | 0 6 |\nC: 风@@来。'))
  const m = score.body.Music
  const events = m.measures.flatMap((bar) => Object.values(bar.voices)[0].map((n) => n.Event))
  const marks = m.marks.map((x) => x.kind)
  assert.deepEqual(
    marks.flatMap((k) => (k.Lyric ? [[k.Lyric.text, k.Lyric.start]] : [])),
    [
      ['春', events[0].id],
      ['风', events[4].id],
      ['来。', events[7].id],
    ],
  )
  assert.deepEqual(marks.find((k) => k.Range)?.Range, {
    name: 'slur',
    args: [],
    start: events[0].id,
    end: events[4].id,
  })
  assert.equal(events[0].before[0].kind.Chord[0].pitch.step, 'D')
  assert.equal(events[5].after[0].kind.Chord[0].pitch.step, 'A')
  assert.deepEqual(marks.find((k) => k.Point?.name === 'mf').Point.anchor, { Before: events[0].id })
})

test('ABC 首次导入保留小调、附点速度、跳小节配词、延长和倚音', () => {
  const score = ok(f.importABC('M:2/4\nL:1/4\nQ:3/8=90\nK:E Minor\n{FG}E F | G A |\nw:春 | 风 _'))
  const m = score.body.Music
  assert.equal(m.key, 'Em')
  const events = m.measures.flatMap((bar) => Object.values(bar.voices)[0].map((n) => n.Event))
  assert.deepEqual(
    events[0].before.map((e) => e.kind.Chord[0].pitch.step),
    ['F', 'G'],
  )
  assert.deepEqual(m.marks.find((x) => x.kind.Point?.name === 'tempo').kind.Point.args, ['90', 'unit=4.'])
  const word = m.marks.find((x) => x.kind.Lyric?.text === '风').kind.Lyric
  assert.equal(word.start, events[2].id)
  assert.equal(word.end, events[3].id)
})

test('JP-Word 首次导入保留奏法及分段歌词的最后一个字', () => {
  const m = ok(
    f.importJPWABC(
      '.Title\nKeyAndMeters = {1=C,2/4}\n.Voice\n{YanYin}1 2 | 3 4 |]\n.Words\nW1@1,1:\n春//来。\nW2@2,1:\n秋风',
    ),
  ).body.Music
  const ids = m.measures.flatMap((bar) => Object.values(bar.voices)[0].map((n) => n.Event.id))
  assert.equal(m.marks.find((x) => x.kind.Point?.name === 'fermata').kind.Point.anchor.Before, ids[0])
  assert.deepEqual(
    m.marks.flatMap(({ kind: { Lyric: l } }) => (l ? [[l.verse, l.start, l.text]] : [])),
    [
      [1, ids[0], '春'],
      [1, ids[3], '来。'],
      [2, ids[2], '秋'],
      [2, ids[3], '风'],
    ],
  )
})

test('MusicXML 首次导入和回读分别对照原谱的房号、歌词延长、记号与连线端点', () => {
  const pitch = '<pitch><step>C</step><octave>4</octave></pitch>'
  const input =
    '<score-partwise><part-list><score-part id="P1"><part-name>V</part-name></score-part></part-list><part id="P1"><measure number="1">' +
    '<barline location="left"><ending number="1" type="start"/><repeat direction="forward"/></barline><attributes><divisions>2</divisions><time><beats>1</beats><beat-type>4</beat-type></time></attributes>' +
    '<direction><direction-type><dynamics><mf/></dynamics></direction-type></direction><note><grace/>' +
    pitch +
    '<type>eighth</type></note>' +
    '<note>' +
    pitch +
    '<duration>1</duration><type>eighth</type><accidental cautionary="yes">natural</accidental><beam number="1">begin</beam><notations><slur type="start"/><technical><fingering>2</fingering></technical></notations><lyric><text>春</text><extend type="start"/></lyric></note>' +
    '<note>' +
    pitch +
    '<duration>1</duration><type>eighth</type><beam number="1">end</beam><notations><slur type="stop"/><fermata/></notations><lyric><extend type="stop"/></lyric></note>' +
    '<barline location="right"><ending number="1" type="stop"/><repeat direction="backward"/></barline></measure></part></score-partwise>'
  const score = ok(f.importMusicXML(input))
  for (const s of [score, ok(f.importMusicXML(ok(f.exportMusicXML(score))))]) {
    const m = s.body.Music,
      [a, b] = Object.values(m.measures[0].voices)[0].map((n) => n.Event)
    const marks = m.marks.map((x) => x.kind)
    assert.equal(a.before.length, 1)
    assert.equal(a.kind.Chord[0].accidental, 'Courtesy')
    assert.deepEqual(marks.find((k) => k.Finger).Finger, { note: a.kind.Chord[0].id, text: '2' })
    assert.deepEqual(marks.find((k) => k.Ending).Ending, {
      start: m.boundaries[0].id,
      end: m.boundaries[1].id,
      passes: [1],
    })
    assert.deepEqual(
      marks.flatMap((k) => (k.Point ? [[k.Point.name, k.Point.anchor.Before]] : [])),
      [
        ['mf', a.id],
        ['fermata', b.id],
      ],
    )
    for (const name of ['beam', 'slur'])
      assert.deepEqual(marks.find((k) => k.Range?.name === name)?.Range, {
        name,
        args: [],
        start: a.id,
        end: b.id,
      })
    assert.deepEqual(marks.find((k) => k.Lyric).Lyric, { text: '春', verse: 1, start: a.id, end: b.id })
  }
})

test('ABC 简写和带方括号的反复房号指向各自的小节边界', () => {
  const score = ok(f.importABC('M:2/4\nL:1/4\nK:C\n|: C D |1 E F :|[2 G A |]'))
  for (const s of [score, ok(f.importABC(ok(f.exportABC(score))))]) {
    const m = s.body.Music
    assert.deepEqual(
      m.marks.flatMap(({ kind: k }) => (k.Ending ? [k.Ending] : [])),
      [1, 2].map((i) => ({ start: m.boundaries[i].id, end: m.boundaries[i + 1].id, passes: [i] })),
    )
  }
})

test('番茄未写末尾拖腔占位时，中间连续休止仍逐个消耗空位', () => {
  const m = ok(f.importFanqie('D:C\nP:2/4\nQ:1 2 | 0 0 | 3 (4 | 4) - |\nC:春风@@又来')).body.Music
  const third = Object.values(m.measures[2].voices)[0]
  assert.equal(m.marks.find((k) => k.kind.Lyric?.text === '又').kind.Lyric.start, third[0].Event.id)
  assert.equal(m.marks.find((k) => k.kind.Lyric?.text === '来').kind.Lyric.start, third[1].Event.id)
})

test('番茄和 JP-Word 读取节奏与混合弧线，跨小节导出回读不变成延音线', () => {
  const samples = [
    ['Fanqie', 'D:C\nP:2/4\nQ: (9 1) | 2 (9 | 9) 3 ||'],
    ['JPWABC', '.Title\nKeyAndMeters = {1=C,2/4}\n.Voice\n(x 1) | 2 (x | x) 3 |]'],
  ]
  for (const [fmt, source] of samples) {
    const score = ok(f['import' + fmt](source))
    for (const s of [score, ok(f['import' + fmt](ok(f['export' + fmt](score))))]) {
      const m = s.body.Music
      const ids = m.measures.flatMap((bar) => Object.values(bar.voices)[0].map((n) => n.Event.id))
      assert.deepEqual(
        m.marks.map((x) => x.kind.Range),
        [
          [0, 1],
          [3, 4],
        ].map(([a, b]) => ({ name: 'slur', start: ids[a], end: ids[b], args: [] })),
      )
    }
  }
  assert.equal(f.importFanqie('D:C\nQ: (9 0) |').ok, false)
})

test('MusicXML 无音高音符可开闭弧线，乐句线导出保留端点并提示类型变化', () => {
  const xml =
    '<score-partwise><part id="P1"><measure number="1">' +
    ['start', 'stop']
      .map(
        (type) =>
          '<note><unpitched/><duration>1</duration><notations><slur type="' + type + '"/></notations></note>',
      )
      .join('') +
    '</measure></part></score-partwise>'
  const s = ok(f.importMusicXML(xml))
  const verify = (score) => {
    const m = score.body.Music
    const [a, b] = Object.values(m.measures[0].voices)[0].map((n) => n.Event)
    assert.deepEqual([a.kind, b.kind], ['Rhythm', 'Rhythm'])
    assert.deepEqual(m.marks[0].kind.Range, { name: 'slur', start: a.id, end: b.id, args: [] })
  }
  verify(s)
  s.body.Music.marks[0].kind.Range.name = 'phrase'
  for (const fmt of ['MusicXML', 'MXL', 'Fanqie', 'JPWABC']) {
    const exported = f['export' + fmt](s)
    assert.ok(exported.warnings.some((w) => w.message.includes('乐句线')))
    verify(ok(f['import' + fmt](ok(exported))))
  }
})

test('番茄的临时声部留在同一谱表，分组、分页与跨小节弧线保持原来的归属', () => {
  const score = ok(
    f.importFanqie(
      'D:C\nP:2/4\nQ1:1&sbf 2 | {dsb (3 4 | 5 6) } 3 4 | 5 6 |\nQ2:1 - | 2 - | 3 - |\nQ3:3 - | 4 - | 5 - |\n[fenye]\nQ1:7 - ||',
    ),
  )
  for (const s of [score, ok(f.importFanqie(ok(f.exportFanqie(score))))]) {
    const m = s.body.Music
    const staves = m.parts.flatMap((p) => p.staves.map((s) => s.id))
    assert.equal(staves.length, 3)
    assert.deepEqual(
      m.staff_groups.map((g) => g.staves),
      [staves],
    )
    assert.deepEqual(
      m.parts[0].voices.map((v) => v.staff),
      [staves[0], staves[0]],
    )
    const aux = m.parts[0].voices[1].id
    const slur = m.marks.find((k) => k.kind.Range?.name === 'slur').kind.Range
    assert.equal(slur.start, m.measures[1].voices[aux][0].Event.id)
    assert.equal(slur.end, m.measures[2].voices[aux][1].Event.id)
    assert.equal(m.boundaries[3].flow, 'Page')
  }
})

test('ABC 跨小节延音只继承续音的变音，并保留超长音的时值', () => {
  const score = ok(f.importABC('K:G\nL:1/4\n=F- | F F | C12 |]'))
  for (const s of [score, ok(f.importABC(ok(f.exportABC(score))))]) {
    const m = s.body.Music
    const [first, next, long] = m.measures.map((b) => Object.values(b.voices)[0].map((n) => n.Event))
    assert.deepEqual(
      next.map((e) => e.kind.Chord[0].pitch.alter),
      [0, 1],
    )
    assert.deepEqual(
      long.map((e) => e.duration),
      Array(3).fill({ unit: 1, dots: 0 }),
    )
    const ids = long.map((e) => e.kind.Chord[0].id)
    assert.deepEqual(
      m.marks.map((x) => x.kind.Tie),
      [
        { from: first[0].kind.Chord[0].id, to: next[0].kind.Chord[0].id },
        { from: ids[0], to: ids[1] },
        { from: ids[1], to: ids[2] },
      ],
    )
  }
  assert.equal(f.importABC('K:G\n=F- | ^F').ok, false)
})

test('ABC 风笛调号、无字段头速度和和弦内外的时值倍率', () => {
  const input = 'T:曲名\nT:别名一\nT:别名二\nM:6/8\nL:1/8\n3/8=120\nK:Hp\n[C2F2] [c/f/]2 G3 |]'
  const score = ok(f.importABC(input))
  assert.equal(score.subtitle, '别名一\n别名二')
  assert.equal(ok(f.importABC(ok(f.exportABC(score)))).subtitle, score.subtitle)
  const m = score.body.Music
  const [a, b, c] = Object.values(m.measures[0].voices)[0].map((n) => n.Event)
  assert.deepEqual([a.duration.unit, b.duration.unit], [4, 8])
  assert.deepEqual(
    [a, b, c].flatMap((e) => e.kind.Chord.map((n) => n.pitch.alter)),
    [1, 1, 1, 1, 0],
  )
  assert.deepEqual(m.marks.find((k) => k.kind.Point?.name === 'tempo').kind.Point.args, ['120', 'unit=4.'])
  assert.equal(f.importABC('K:C\n[C2E3]').ok, false)
})

test('ABC 的圆滑线从倚音起弧，跨 ABC 和 MusicXML 转换时端点不变', () => {
  const score = ok(f.importABC('M:2/4\nL:1/4\nK:C\n({cd}e) f | {a}(g f) |]'))
  for (const s of [
    score,
    ok(f.importABC(ok(f.exportABC(score)))),
    ok(f.importMusicXML(ok(f.exportMusicXML(score)))),
  ]) {
    const m = s.body.Music
    const [a, , b, c] = m.measures.flatMap((bar) => Object.values(bar.voices)[0].map((n) => n.Event))
    assert.deepEqual(
      m.marks.map((x) => [x.kind.Range.start, x.kind.Range.end]),
      [
        [a.before[0].id, a.id],
        [b.id, c.id],
      ],
    )
  }
})

test('ABC 小节内房号只包含分支部分，明确换行与 ABA 回跳保留', () => {
  const score = ok(f.importABC('L:1/4\nP:ABA\nK:C\nP:A\nC D [1 E F :| [2 G A ||\nP:B\nB c |!d e |]'))
  for (const s of [score, ok(f.importABC(ok(f.exportABC(score))))]) {
    const m = s.body.Music
    assert.equal(m.boundaries[1].line, 'Hidden')
    assert.equal(m.boundaries[4].flow, 'Line')
    assert.deepEqual(
      m.marks.flatMap((x) => (x.kind.Ending ? [x.kind.Ending.start] : [])),
      [m.boundaries[1].id, m.boundaries[2].id],
    )
    assert.deepEqual(
      m.marks.flatMap((x) => (x.kind.Navigation ? [x.kind.Navigation] : [])),
      [
        { name: 'fine', anchor: { End: m.measures[2].id } },
        { name: 'dcAlFine', anchor: { End: m.measures[4].id } },
      ],
    )
  }
})

test('MusicXML 文字区分随音符和固定拍位，负偏移从当前拍位计算', () => {
  const input =
    '<score-partwise><part id="P1"><measure number="1"><attributes><divisions>5</divisions></attributes>' +
    '<direction placement="above"><direction-type><words>轻快</words></direction-type></direction>' +
    '<note><pitch><step>C</step><octave>4</octave></pitch><duration>5</duration></note>' +
    '<direction placement="below"><direction-type><words>收</words></direction-type><offset>-1</offset><voice>1</voice></direction>' +
    '</measure></part></score-partwise>'
  const score = ok(f.importMusicXML(input))
  for (const s of [score, ok(f.importMXL(ok(f.exportMXL(score))))]) {
    const m = s.body.Music,
      bar = m.measures[0],
      note = Object.values(bar.voices)[0][0].Event
    const words = m.marks.map((k) => k.kind.Point)
    assert.deepEqual(
      words.find((p) => p.args[0] === '轻快'),
      {
        name: 'text',
        scope: { Voice: m.parts[0].voices[0].id },
        args: ['轻快', 'above'],
        anchor: { Before: note.id },
      },
    )
    const fixed = words.find((p) => p.args[0] === '收')
    assert.deepEqual(fixed.args, ['收', 'below'])
    assert.deepEqual(fixed.anchor, { Fixed: [bar.id, { num: 1, den: 5 }] })
  }
})

test('MusicXML 往返保留分部、小节编号、隐藏休止、三连音括号和歌词词内位置', () => {
  const score = ok(f.importABC(melody))
  const m = score.body.Music
  m.parts[0].name = '钢琴 A'
  m.measures[1].number = '12a'
  const [group, , rest] = Object.values(m.measures[1].voices)[0]
  group.Tuplet.bracket = false
  rest.Event.hidden = true
  m.marks[0].kind.Lyric.position = 'begin'
  const back = ok(f.importMusicXML(ok(f.exportMusicXML(score)))).body.Music
  assert.equal(back.parts[0].name, '钢琴 A')
  assert.equal(back.measures[1].number, '12a')
  const seq = Object.values(back.measures[1].voices)[0]
  assert.equal(seq[0].Tuplet.bracket, false)
  assert.equal(seq[2].Event.hidden, true)
  assert.equal(back.marks[0].kind.Lyric.position, 'begin')
})

test('MusicXML 和 MXL 首次导入及回读保留谱头、歌词和表情字体，局部冲突不覆盖整谱', () => {
  const input =
    '<score-partwise><work><work-title>序曲</work-title></work>' +
    '<defaults><word-font font-style="italic" font-family="Times New Roman"/><lyric-font font-size="11.5" font-family="KaiTi"/></defaults>' +
    '<credit><credit-type>title</credit-type><credit-words font-size="24" font-weight="bold">序曲</credit-words></credit>' +
    '<part-list><score-part id="P"><part-name>Solo</part-name></score-part></part-list>' +
    '<part id="P"><measure number="1"><attributes><divisions>1</divisions></attributes>' +
    '<note><pitch><step>C</step><octave>4</octave></pitch><duration>1</duration><lyric><text font-weight="bold">春</text></lyric></note>' +
    '<note><pitch><step>D</step><octave>4</octave></pitch><duration>1</duration><lyric><text font-size="20" font-weight="bold">风</text></lyric></note>' +
    '</measure></part></score-partwise>'
  const result = f.importMusicXML(input)
  const score = ok(result)
  assert.ok(result.warnings.some((d) => d.message.includes('局部歌词')))
  for (const s of [
    score,
    ok(f.importMusicXML(ok(f.exportMusicXML(score)))),
    ok(f.importMXL(ok(f.exportMXL(score)))),
  ]) {
    assert.deepEqual(s.print.fonts, {
      title: { size: '24pt', bold: true },
      lyric: { family: 'KaiTi', size: '11.5pt', bold: true },
      expression: { family: 'Times New Roman', italic: true },
    })
  }
})

test('ABC 字体指令与 JP-Word 的毫米字号按文字用途映射', () => {
  const abc = ok(
    f.importABC(
      'X:1\n%%titlefont Times New Roman 24\n%%vocalfont Arial-BoldItalic 12\nT:春\nK:C\nC D |]\nw:春 风',
    ),
  )
  assert.deepEqual(abc.print.fonts.title, { family: 'Times New Roman', size: '24pt' })
  assert.deepEqual(abc.print.fonts.lyric, { family: 'Arial', size: '12pt', bold: true, italic: true })
  assert.deepEqual(ok(f.importABC(ok(f.exportABC(abc)))).print.fonts, abc.print.fonts)
  const jp = ok(
    f.importJPWABC(
      '.Fonts\nTitle = 宋体, 6.35, [B]\nLyric = 楷体, 3.5, [B,I]\n.Title\nTitle = 春\n.Voice\n1 2 |]\n.Words\nW1:春风',
    ),
  )
  assert.deepEqual(jp.print.fonts.title, { family: '宋体', size: '18pt', bold: true, italic: false })
  assert.deepEqual(jp.print.fonts.lyric, { family: '楷体', size: '9.9213pt', bold: true, italic: true })
  assert.deepEqual(ok(f.importJPWABC(ok(f.exportJPWABC(jp)))).print.fonts, jp.print.fonts)
})

test('番茄项目读写 page_config，导出纯脚本会提示字体损失', () => {
  const input = JSON.stringify({
    code: 'B:春\nD:C\nP:2/4\nQ:1 2 ||',
    page_config: JSON.stringify({
      biaoti_font: 'SimSun',
      biaoti_size: '32',
      fubiaoti_size: '20',
      geci_font: 'KaiTi',
      geci_size: '16',
    }),
  })
  const score = ok(f.importFanqie(input))
  assert.deepEqual(score.print.fonts, {
    title: { family: 'SimSun', size: '24pt' },
    subtitle: { family: 'SimSun', size: '15pt' },
    lyric: { family: 'KaiTi', size: '12pt' },
  })
  assert.deepEqual(ok(f.importFanqie(ok(f.exportFanqieProject(score)))).print.fonts, score.print.fonts)
  assert.ok(f.exportFanqie(score).warnings.some((d) => d.message.includes('字体')))
})

test('读取 MusicXML 的缩放、纸张和四边页边距，写回时页面与字体共用 defaults', () => {
  const xml =
    '<score-partwise><defaults><scaling><millimeters>8</millimeters><tenths>40</tenths></scaling>' +
    '<page-layout><page-height>800</page-height><page-width>1200</page-width><page-margins type="both">' +
    '<left-margin>125</left-margin><right-margin>0</right-margin><top-margin>40</top-margin><bottom-margin>60</bottom-margin>' +
    '</page-margins></page-layout><lyric-font font-family="KaiTi"/></defaults>' +
    '<part-list><score-part id="P"><part-name>声乐</part-name></score-part></part-list>' +
    '<part id="P"><measure number="1"><note><rest/><duration>1</duration><type>quarter</type></note></measure></part></score-partwise>'
  const first = ok(f.importMusicXML(xml))
  assert.deepEqual(first.print, {
    hide: [],
    paper: { Custom: ['160mm', '240mm'] },
    landscape: true,
    margins: ['8mm', '0mm', '12mm', '25mm'],
    line_gap: '2mm',
    fonts: { lyric: { family: 'KaiTi' } },
  })
  assert.deepEqual(ok(f.importMXL(ok(f.exportMXL(first)))).print, first.print)
})

test('ABC 页面指令和番茄横向项目在各自的单位下保留实际页边距', () => {
  const abc = ok(
    f.importABC(
      'X:1\n%%pagewidth 14.8cm\n%%pageheight 21cm\n%%landscape 1\n%%leftmargin 1in\n%%botmargin 0cm\nK:C\nC D |]',
    ),
  )
  assert.deepEqual(abc.print, {
    hide: [],
    paper: 'A5',
    landscape: true,
    margins: ['15mm', '15mm', '0mm', '25.4mm'],
  })
  assert.deepEqual(ok(f.importABC(ok(f.exportABC(abc)))).print, abc.print)
  const project = ok(
    f.importFanqie(
      JSON.stringify({
        code: 'B:春\nD:C\nP:2/4\nQ:1 2 ||',
        page_config: {
          page: 'A4_horizontal',
          margin_top: 100,
          margin_bottom: 0,
          margin_left: 141.5,
          margin_right: 0,
        },
      }),
    ),
  )
  assert.deepEqual(project.print, {
    hide: [],
    paper: 'A4',
    landscape: true,
    margins: ['21mm', '0mm', '0mm', '29.7mm'],
  })
  assert.deepEqual(ok(f.importFanqie(ok(f.exportFanqieProject(project)))).print, project.print)
})

test('JPWABC 的 Paper 在宽高后依次读写上、右、下、左四边页边距', () => {
  const jp = ok(f.importJPWABC('.Options\nPaper = 210, 297, 10, 12, 14, 16\n.Voice\n1 2 |]'))
  assert.equal(jp.print.paper, 'A4')
  assert.deepEqual(jp.print.margins, ['10mm', '12mm', '14mm', '16mm'])
  jp.print.margins = ['8mm', '11mm', '13mm', '20mm']
  assert.match(ok(f.exportJPWABC(jp)), /^Paper = 210, 297, 8, 11, 13, 20$/m)
})

test('MusicXML 双层三连音往返保留内外括号、实际拍位和中途换谱号', () => {
  // 外层第一个八分位置再分成三个十六分音符，累计比例为 9:4。
  const note = (ticks, actual, normal, tags = '') =>
    '<note><pitch><step>C</step><octave>4</octave></pitch><duration>' + ticks + '</duration>' +
    '<time-modification><actual-notes>' + actual + '</actual-notes><normal-notes>' + normal +
    '</normal-notes></time-modification><notations>' + tags + '</notations></note>'
  const xml = '<score-partwise><part id="P"><measure number="1"><attributes><divisions>9</divisions></attributes>' +
    note(1, 9, 4, '<tuplet type="start" number="1" bracket="yes"/><tuplet type="start" number="2" bracket="no"/>') +
    note(1, 9, 4) + note(1, 9, 4, '<tuplet type="stop" number="2"/>') +
    '<attributes><clef><sign>F</sign><line>4</line></clef></attributes>' +
    note(3, 3, 2) + note(3, 3, 2, '<tuplet type="stop" number="1"/>') +
    '</measure></part></score-partwise>'
  const score = ok(f.importMusicXML(xml))
  const saved = ok(f.exportMusicXML(score))
  const divisions = Number(saved.match(/<divisions>(\d+)/)[1])
  assert.deepEqual([...saved.matchAll(/<duration>(\d+)/g)].map(m => Number(m[1]) / divisions),
    [1/9, 1/9, 1/9, 1/3, 1/3])
  for (const { body: { Music: music } } of [score, ok(f.importMusicXML(saved))]) {
    const group = Object.values(music.measures[0].voices)[0][0].Tuplet
    assert.equal(group.bracket, true)
    assert.equal(group.children[0].Tuplet.bracket, false)
    const clef = music.marks.find(m => m.kind.Point?.name === 'toClef').kind.Point
    assert.deepEqual(clef.args, ['bass'])
    assert.equal(clef.anchor.Before, group.children[1].Event.id)
  }
})

test('文本格式导入先检查实际字节数，字符串按 UTF-8 计量', () => {
  const bytes = new Uint8Array(16 * 1024 * 1024 + 1)
  for (const read of [f.importABC, f.importFanqie, f.importJPWABC, f.importMusicXML, f.importNotaScore]) {
    const result = read(bytes)
    assert.equal(result.data, null)
    assert.match(result.errors[0].message, /16 MiB/)
  }
  const result = f.importABC('T:' + '音'.repeat(6 * 1024 * 1024) + '\nK:C\nC')
  assert.match(result.errors[0].message, /16 MiB/)
})

test('ABC 限制单音拆分和全谱累计展开，异常休止符给出原文行号', () => {
  const read = body => f.importABC('K:C\nL:1\n' + body)
  assert.match(read('C65535').errors[0].message, /单音时值/)
  assert.match(read('[' + 'C'.repeat(1600) + ']128').errors[0].message, /音符数/)
  assert.equal(Object.values(ok(read('C128')).body.Music.measures[0].voices)[0].length, 128)
  assert.match(read('z128 '.repeat(1563)).errors[0].message, /事件数/)
  for (const rest of ['^z', "z'", '_x', 'Z,']) {
    const error = read(rest).errors[0]
    assert.equal(error.line, 3)
    assert.match(error.message, /休止符/)
  }
  assert.match(f.importABC('M:65+64/8\nK:C\nC').errors[0].message, /拍号/)
})

test('番茄项目的页面设置只接受对象或对应的 JSON 文本', () => {
  for (const page_config of ['{', '[]', 12]) {
    const result = f.importFanqie(JSON.stringify({ code: 'V:1.0\nD:C\nP:4/4\nQ1:1 |', page_config }))
    assert.match(result.errors[0].message, /页面设置/)
  }
})
