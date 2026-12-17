import type { Report } from '../core/diagnostics.js'
import type { FontRole, PrintFont, NotaScore } from '../core/model.js'
import { points, fontSpec, setFont } from '../shared/fonts.js'
import { xmlPage } from './pages.js'
import { escapeXML as esc, type Element } from './xml.js'

function readFont(item: Element, r: Report) {
  const a = item.attrs
  return fontSpec(
    r,
    a['font-family'],
    a['font-size'] === undefined ? undefined : Number(a['font-size']),
    a['font-weight'] === undefined ? undefined : a['font-weight'] === 'bold',
    a['font-style'] === undefined ? undefined : a['font-style'] === 'italic',
  )
}

const roles = ['title', 'subtitle', 'composer', 'lyricist', 'arranger', 'credit'] as const
function headerRole(role: (typeof roles)[number]): FontRole {
  return role === 'title' || role === 'subtitle' ? role : 'credit'
}

export function readXMLFonts(root: Element, score: NotaScore, r: Report) {
  const defaults = root.get('defaults')
  const word = defaults?.get('word-font')
  if (word) setFont(score, 'expression', readFont(word, r), r)
  if (defaults?.get('music-font')) r.warn('音乐符号使用内置 Bravura，未切换音乐字体')
  for (const node of defaults?.all('lyric-font') ?? []) {
    if (node.attrs.number || node.attrs.name) r.warn('分段歌词字体已合并为整谱歌词字体')
    setFont(score, 'lyric', readFont(node, r), r)
  }
  for (const credit of root.all('credit')) {
    const tag = credit.value('credit-type').toLowerCase()
    const parts = credit.all('credit-words')
    const text = parts
      .map((part) => part.text)
      .join('')
      .trim()
    if (!text) continue
    const key = roles.find((k) => k === tag) ?? roles.find((k) => score[k]?.trim() === text)
    if (!key) {
      if (parts.some((p) => Object.keys(p.attrs).some((k) => k.startsWith('font-'))))
        r.warn('未匹配的页眉页脚文字无法指定字体')
      continue
    }
    if (!score[key]) score[key] = text
    for (const part of parts) setFont(score, headerRole(key), readFont(part, r), r)
  }

  // 局部属性只有在整组文字的有效值相同时才能提升到整谱，避免改动其他音节。
  const samples = new Map<FontRole, PrintFont>()
  function observe(role: FontRole, item: Element) {
    const font = { ...score.print.fonts?.[role], ...readFont(item, r) }
    const first = samples.get(role)
    if (!first) {
      samples.set(role, font)
      return
    }
    for (const key of ['family', 'size', 'bold', 'italic'] as const) {
      if (first[key] !== font[key]) {
        delete first[key]
        r.warn('未保留局部' + (role === 'lyric' ? '歌词' : '表情文字') + '的不同字体样式')
      }
    }
  }
  for (const part of root.all('part'))
    for (const bar of part.all('measure'))
      for (const child of bar.children) {
        if (child.name === 'note')
          for (const lyric of child.all('lyric')) for (const text of lyric.all('text')) observe('lyric', text)
        if (child.name === 'direction')
          for (const type of child.all('direction-type'))
            for (const item of type.children)
              if (item.name === 'words' || item.name === 'metronome') observe('expression', item)
      }
  for (const [role, font] of samples) {
    if (Object.keys(font).length) {
      const fonts = (score.print.fonts ??= {})
      fonts[role] = { ...fonts[role], ...font }
    }
  }
}

function attrs(font: PrintFont) {
  const pt = points(font.size)
  return (
    (font.family ? ' font-family="' + esc(font.family) + '"' : '') +
    (pt ? ' font-size="' + pt + '"' : '') +
    (font.bold === undefined ? '' : ' font-weight="' + (font.bold ? 'bold' : 'normal') + '"') +
    (font.italic === undefined ? '' : ' font-style="' + (font.italic ? 'italic' : 'normal') + '"')
  )
}

export function xmlFonts(score: NotaScore, r: Report) {
  const fonts = score.print.fonts ?? {}
  let out = xmlPage(score.print)
  if (fonts.expression) out += '<word-font' + attrs(fonts.expression) + '/>'
  if (fonts.lyric) out += '<lyric-font' + attrs(fonts.lyric) + '/>'
  if (out) out = '<defaults>' + out + '</defaults>'
  const written = new Set<FontRole>()
  for (const key of roles) {
    const role = headerRole(key)
    const font = fonts[role]
    if (!font || !score[key]) continue
    out +=
      '<credit page="1"><credit-type>' +
      key +
      '</credit-type><credit-words' +
      attrs(font) +
      ' justify="' +
      (role === 'credit' ? 'right' : 'center') +
      '">' +
      esc(score[key]!) +
      '</credit-words></credit>'
    written.add(role)
  }
  for (const key of ['title', 'subtitle', 'credit'] as const)
    if (fonts[key] && !written.has(key)) r.warn('MusicXML 不保留没有对应文字的谱头字体')
  if (fonts.note || fonts.keyMeter) r.warn('MusicXML 不保留简谱数字和调拍号字体')
  return out
}
