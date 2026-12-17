import { checkEvents, checkNotes, checkSize } from './core/limits.js'
import { supported, convert, check, type Conversion } from './core/diagnostics.js'
import type { NotaScore } from './core/model.js'

export const notaScoreVersion = 1

function parse(text: string) {
  let value
  try { value = JSON.parse(text) } catch { throw Error('无法读取 NotaScore JSON') }
  check(value && typeof value === 'object' && !Array.isArray(value), '请选择 NotaScore 乐谱文件')
  return value
}

// 文件层检查版本和文档形状。乐谱的计时、引用等语义仍由 Core 校验。
function validate(score: NotaScore) {
  check(['Staff', 'Jianpu', 'Mixed', 'Single'].includes(score.view) && Array.isArray(score.print?.hide),
    '缺少有效的谱式或排版设置')
  const body = score.body
  check(body && typeof body === 'object' && (('Music' in body) !== ('Symbols' in body)), '缺少有效的乐谱正文')
  if ('Music' in body) {
    const music = body.Music as Record<string, unknown>
    check(music && ['parts', 'measures', 'boundaries', 'marks'].every(key => Array.isArray(music[key])),
      'NotaScore 乐谱结构不完整')
  } else check(Array.isArray(body.Symbols), '无效的符号列表')
}

// 原生文件不经过 Builder，按谱树累计连音、震音和倚音，避免递归处理深层输入。
function checkMusicSize(music: { measures: { voices: Record<string, unknown> }[] }) {
  let events = 0, notes = 0
  const pending: unknown[] = []
  for (const bar of music.measures) {
    check(bar?.voices && typeof bar.voices === 'object', '小节缺少声部')
    for (const voice of Object.values(bar.voices)) {
      pending.push(voice)
      while (pending.length) {
        const list = pending.pop()
        check(Array.isArray(list), '无效的乐谱事件列表')
        for (const node of list) {
          check(node && typeof node === 'object', '无效的乐谱事件')
          if (node.Tuplet) pending.push(node.Tuplet.children)
          else if (node.Tremolo) pending.push(node.Tremolo.events)
          else {
            const event = node.Event ?? node
            checkEvents(++events)
            const chord = event.kind?.Chord
            if (Array.isArray(chord)) checkNotes(notes += chord.length)
            if (event.before?.length) pending.push(event.before)
            if (event.after?.length) pending.push(event.after)
          }
        }
      }
    }
  }
}

export function importNotaScore(input: string | Uint8Array): Conversion<NotaScore>
export function importNotaScore(input: string | Uint8Array, options: { raw: true }): Conversion<string>
export function importNotaScore(input: string | Uint8Array, options?: { raw: true }) {
  return convert('notascore', () => {
    checkSize(input)
    const text = typeof input === 'string' ? input.replace(/^\uFEFF/, '') : new TextDecoder('utf-8', { fatal: true }).decode(input)
    const { format, version, ...score } = parse(text)
    check(format === 'NotaScore' && Number.isInteger(version), '缺少 NotaScore 格式标识或版本号')
    supported(version === notaScoreVersion, '不支持 NotaScore 文件版本 ' + version + '，当前支持版本 ' + notaScoreVersion)
    validate(score)
    if (score.body.Music) checkMusicSize(score.body.Music)
    // Core 可忽略顶层的文件标识和版本。传回原文可以保留 JS 安全整数范围之外的数值。
    return options?.raw ? text : score as NotaScore
  })
}

export function exportNotaScore(input: NotaScore | string): Conversion<string> {
  return convert('notascore', () => {
    const text = typeof input === 'string' ? input.trim() : JSON.stringify(input)
    const score = parse(text)
    check(!('format' in score || 'version' in score), '请传入未封装的 NotaScore 模型')
    validate(score)
    return '{"format":"NotaScore","version":' + notaScoreVersion + ',' + text.slice(1)
  })
}
