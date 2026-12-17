import { test } from 'node:test'
import assert from 'node:assert/strict'
import { parseScript, writeScript, validateScript, validateScore, renderSvg, SourceError } from '../.generated/core/node.js'

test('原生谱码独立读写，语法错误与计拍提示分开返回', async () => {
  const bad = 'C4\r\nD4 R4'
  const report = await validateScript(bad)
  assert.equal(report.valid, false)
  assert.equal(report.error.line, 2)
  assert.equal(report.error.column, 4)
  assert.equal(bad.slice(report.error.offset), 'R4')
  await assert.rejects(parseScript(bad), SourceError)
  const score = await parseScript('[nota time=4/4] C4/1 | D4')
  const check = await validateScore(score)
  assert.equal(check.valid, true)
  assert.equal(check.issues[0].bar, 2)
  assert.equal(check.issues[0].kind, 'Underfull')
  score.body.Music.parts[0].name = '声乐'
  score.body.Music.measures[1].number = '3a'
  const text = await writeScript(score)
  assert.match(text, /!part\("声乐"\).*barNumber\("3a"\)/)
  assert.equal(await writeScript(await parseScript(text)), text)
  score.body.Music.parts = []
  assert.equal((await validateScore(score)).valid, false)
  await assert.rejects(writeScript(score))
})

test('印刷编号和分部名出现在每种谱式，显式括号、歌词连字符和延长线影响简谱', async () => {
  for (const mode of ['staff', 'single', 'mixed', 'jianpu']) {
    const svg = await renderSvg('!part("Violin I"){C4 | !barNumber("12a") D4}', { mode, embedFonts: false })
    assert.match(svg, /Violin I/)
    assert.match(svg, /12a/)
  }
  const render = s => renderSvg(s, { mode: 'jianpu', embedFonts: false })
  const triplet = b => render('!triplet(bracket=' + b + '){C4/8 D4/8 E4/8}')
  assert.match(await triplet(true), /tuplet-line/)
  assert.doesNotMatch(await triplet(false), /tuplet-line|tuplet-arc/)
  assert.notEqual(await render('!lyric("Hel",position=begin) C4 !lyric("lo",position=end) D4'),
    await render('!lyric("Hel") C4 !lyric("lo") D4'))
  assert.notEqual(await render('!lyric("春"){C4 D4 | !lineBreak E4 F4}'), await render('!lyric("春") C4 D4 | !lineBreak E4 F4'))
})

test('同拍记号和交叉歌词延长线往返后保留谱面', async () => {
  for (const source of [
    '!at(0){!tempo(60)} !tempo(90) C4 D4',
    '!at(0,global){!p} !at(before,global){!mf} C4 D4',
    '!lyric("春",verse=2,until=a) C4 !lyric("风",until=b) D4 E4 !end(a) F4 !end(b)',
  ]) {
    const score = await parseScript(source)
    score.body.Music.marks.reverse()
    const reopened = await parseScript(await writeScript(score))
    const options = { embedFonts: false }
    assert.equal(await renderSvg(reopened, options), await renderSvg(score, options))
  }
})

test('谱面宽度校验和排版共用左右留白下限，线距和局部留白仍可小于该下限', async () => {
  const score = await parseScript('[nota lineGap=1mm] !space(1mm) C4 D4')
  score.print.width = '3.5277mm'
  const report = await validateScore(score)
  assert.equal(report.valid, false)
  assert.match(report.error.message, /谱面宽度/)
  assert.equal((await validateScript('[nota width=3.5277mm] C4 D4')).valid, false)
  await assert.rejects(renderSvg(score), /谱面宽度/)
  await assert.rejects(renderSvg('C4', { width: 10 }), /谱面宽度/)
  await assert.rejects(renderSvg('C4', { layoutOptions: { columnWidthMm: 2 } }), /谱面宽度/)

  score.print.width = '3.5278mm'
  assert.equal((await validateScore(score)).valid, true)
  assert.match(await renderSvg(score, { embedFonts: false }), /<svg/)
})

test('连音中间拍位或谱行宽度超限时返回排版错误，同一引擎仍能渲染正常乐谱', async () => {
  const fractional = '[nota view=mixed,time=4/4] ' +
    '!tuplet(25013,6829){!tuplet(25031,1){!tuplet(10007,1){C4/4}}} ' +
    '!tuplet(25033,1){!tuplet(25037,1){!tuplet(10007,1){C4/2}}}'
  const wide = '[nota view=staff,time=4/4] !tuplet(1,50000){!tuplet(1,50000){!tuplet(1,50000){!tuplet(1,50000){C4/4}}}}'
  for (const [source, mode, message] of [
    [fractional, 'mixed', /时值超出精确表示范围/],
    [wide, 'staff', /谱行过宽/],
    [wide, 'mixed', /谱行过宽/],
  ]) {
    const options = { mode, embedFonts: false }
    const normal = '!triplet{C4/8 D4/8 E4/8} F4/2'
    const expected = await renderSvg(normal, options)
    assert.equal((await validateScript(source)).valid, true)
    await assert.rejects(renderSvg(source, options), message)
    assert.equal(await renderSvg(normal, options), expected)
  }
})

test('谱码和结构化乐谱都拒绝过大拍号和极小线距，边界值能正常排版', async () => {
  const score = await parseScript('[nota time=4/4] C4')
  for (const [groups, unit] of [[[65535], 1], [[64, 65], 4], [[1], 32768], [Array(129).fill(1), 8]]) {
    score.body.Music.meter = { fixed: { groups, unit } }
    assert.equal((await validateScore(score)).valid, false)
    assert.equal((await validateScript('[nota time=' + groups.join('+') + '/' + unit + '] C4')).valid, false)
  }
  score.body.Music.meter = { fixed: { groups: [64, 64], unit: 128 } }
  score.print.line_gap = '1e-308mm'
  await assert.rejects(renderSvg(score), /线距|间距/)
  assert.equal((await validateScript('[nota lineGap=0.099mm] C4')).valid, false)
  score.print.line_gap = '0.1mm'
  for (const mode of ['staff', 'mixed', 'jianpu']) {
    const svg = await renderSvg(score, { mode, embedFonts: false })
    assert.match(svg, /<svg/)
    assert.doesNotMatch(svg, /NaN|Infinity|\binf\b/)
  }
})
