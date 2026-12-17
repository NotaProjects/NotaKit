import assert from 'node:assert/strict'
import test from 'node:test'
import './script-api.mjs'
import { buildPlaybackTimeline, parseScript, renderSvg, SourceError } from '../.generated/core/node.js'

test('Node 的谱码和 NotaScore 入口共用演奏顺序，结构化谱保留事件 ID', async () => {
  const source = '[nota time=2/4] |: !tempo(120) C4 ~ C4 :| <E4 G4>/2'
  const [score, timeline] = await Promise.all([parseScript(source), buildPlaybackTimeline(source)])
  assert.deepEqual(await buildPlaybackTimeline(score), timeline)
  assert.equal(timeline.duration, 3)
  assert.deepEqual(timeline.notes.map(n => n.start), [0, 1, 2, 2])
  assert.equal(timeline.anchors[2].occurrence, 2)
  assert.deepEqual(timeline.anchors[2].events, timeline.anchors[0].events)
  await assert.rejects(buildPlaybackTimeline('C4 R4'), SourceError)
})

test('无需浏览器，独立 NotaScore 可直接生成带字体和许可的 SVG', async () => {
  const score = { view: 'Staff', print: { hide: [] }, body: { Symbols: [{ id: 8, args: ['presto'] }] } }
  const [svg, script] = await Promise.all([renderSvg(score), renderSvg('!symbol(presto)')])
  assert.ok(svg === script)
  assert.match(svg, /<svg .*viewBox=/)
  assert.match(svg, /data:font\/woff2;base64,/)
  assert.match(svg, /Tinos Project Authors/)
  assert.doesNotMatch(svg, /Steinberg Media Technologies/)
  score.body.Symbols.push({ id: 8, args: ['ff'] })
  await assert.rejects(renderSvg(score), /独立符号/)
})

test('谱内印刷宽度优先，可以单次覆盖谱式并省略字体', async () => {
  const source = '[nota view=jianpu,width=120mm] !lyric("春&秋") C4 D4 E4 F4'
  const plain = { embedFonts: false }
  const svg = await renderSvg(source, { ...plain, width: 180 })
  assert.equal(svg, await renderSvg(source, { ...plain, mode: 'jianpu' }))
  assert.notEqual(svg, await renderSvg(source, { ...plain, mode: 'staff' }))
  assert.match(svg, /春&amp;秋/)
  assert.doesNotMatch(svg, /@font-face/)
})

test('谱码错误报告原文行列，排版参数错误不影响下一次调用', async () => {
  await assert.rejects(renderSvg('C4\n!unknown('), e => e instanceof SourceError && e.line === 2 && e.column > 0)
  await assert.rejects(renderSvg('C4', { width: 0 }), /宽度/)
  await assert.rejects(renderSvg('C4', { mode: 'other' }), /谱式/)
  assert.match(await renderSvg('C4'), /Steinberg Media Technologies/)
})

test('各谱式隐藏谱头时不占位，调拍和音符与未填谱头一致', async () => {
  const fields = 'title="茉莉花",subtitle="江苏民歌",lyricist="甲",composer="乙",arranger="丙",credit="合唱版"'
  const music = 'key=G,time=2/4] G4 A4'
  const source = '[nota ' + fields + ',' + music
  for (const mode of ['staff', 'mixed', 'jianpu', 'single']) {
    const options = { mode, embedFonts: false }
    const svg = await renderSvg(source, options)
    for (const text of ['茉莉花', '江苏民歌', '作词：甲', '作曲：乙', '编曲：丙', '合唱版']) assert.ok(svg.includes(text), mode + text)
    const plain = await renderSvg('[nota ' + music, options)
    assert.equal(await renderSvg(source, { ...options, layoutOptions: { showHeader: false } }), plain)
    assert.equal(await renderSvg('[nota hide=(header),' + fields + ',' + music, options), plain)
  }
})

test('连续排版保留换行和线距，指定栏宽覆盖谱内宽度，原谱仍可独立分页', async () => {
  const source = '[nota title="A],width=99mm",paper=A4,width=150mm,lineGap=2mm] C4 | !pageBreak D4'
  const layoutOptions = { pagination: 'continuous', columnWidthMm: 92.5 }
  const options = { layoutOptions, embedFonts: false }
  for (const mode of ['staff', 'mixed', 'jianpu', 'single']) {
    const expected = '[nota title="A],width=99mm",width=92.5mm,lineGap=2mm] C4 | !lineBreak D4'
    assert.equal(await renderSvg(source, { ...options, mode }), await renderSvg(expected, { mode, embedFonts: false }))
    assert.equal(await renderSvg(source, { ...options, mode, layoutOptions: { ...layoutOptions, showHeader: false } }),
      await renderSvg('[nota width=92.5mm,lineGap=2mm] C4 | !lineBreak D4', { mode, embedFonts: false }))
  }
  assert.match(await renderSvg(source, { embedFonts: false }), /data-paper="A4"/)
  assert.equal(await renderSvg('[nota lineGap=2mm]', options),
    await renderSvg('[nota width=92.5mm,lineGap=2mm]', { embedFonts: false }))
  await assert.rejects(renderSvg(source, { layoutOptions: { columnWidthMm: NaN } }), /栏宽/)
})

test('谱头、歌词和表情字体独立生效，简谱数字和调拍号分别排版', async () => {
  const script =
    '[nota title="Title",subtitle="Sub",credit="Credit",key=D,time=2/4,' +
    'titleFont=("Arial",24pt,bold),subtitleFont=("SimSun"),creditFont=("KaiTi"),' +
    'lyricFont=("Lyric",14pt,italic),expressionFont=("Words",16pt),noteFont=("Digits",17pt),keyMeterFont=("Key",12pt)] ' +
    '!text("dolce") !lyric("Hi") D4 E4 |]'
  for (const mode of ['staff', 'jianpu', 'mixed', 'single']) {
    const svg = await renderSvg(script, { mode, embedFonts: false })
    const face = (family, text) => {
      const tag = [...svg.matchAll(/<text\b([^>]*)>([^<]+)<\/text>/g)].find(
        ([, a, t]) => t === text && a.includes('font-family="' + family + '"'),
      )
      assert.ok(tag, mode + ' ' + family + ' ' + text)
      return tag[1]
    }
    assert.match(face('Arial', 'Title'), /font-weight="bold"/)
    face('SimSun', 'Sub')
    face('KaiTi', 'Credit')
    assert.match(face('Lyric', 'Hi'), /font-style="italic"/)
    const expression = face('Words', 'dolce')
    if (mode === 'jianpu' || mode === 'mixed') {
      face('Key', 'D')
      face('Key', '2')
      face('Key', '4')
      const digit = face('Digits', '1')
      if (mode === 'jianpu') {
        assert.match(expression, /font-size="16"/)
        assert.match(digit, /font-size="17"/)
      }
    }
  }
  for (const bad of ['titleFont=(0pt)', 'noteFont=(bold,regular)', 'lyricFont=("a;url(b)")']) {
    await assert.rejects(renderSvg('[nota ' + bad + '] C4'), /字号|字体/)
  }
})

test('纸张实际宽高用于四种谱式，手动换页按单页高度拼接，连续模式可覆盖纸张', async () => {
  const source = '[nota paper=(160mm,240mm),orientation=landscape,margins=(8mm,7mm,6mm,25mm)] C4 | !pageBreak D4'
  for (const mode of ['staff', 'mixed', 'jianpu', 'single']) {
    const svg = await renderSvg(source, { mode, embedFonts: false })
    const [, width, height] = /width="([\d.]+)pt" height="([\d.]+)pt"/.exec(svg)
    assert.ok(Math.abs((Number(width) * 25.4) / 72 - 240) < 1e-6)
    assert.ok(Math.abs((Number(height) * 25.4) / 72 - 320) < 1e-6)
  }
  const continuous = await renderSvg(source, { embedFonts: false, layoutOptions: { pagination: 'continuous' } })
  assert.doesNotMatch(continuous, /data-paper=/)
  await assert.rejects(renderSvg('[nota paper=A5,margins=(0mm,74mm,0mm,74mm)] C4'), /页边距/)
})
