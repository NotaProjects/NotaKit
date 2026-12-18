import type { Diagnostic, Conversion } from '@notakit/formats'
import { importNotaScore, exportNotaScore } from '@notakit/formats/notascore'
import { parseSource, type NotaEditorInstance } from '@notakit/vue'

const exchange = {
  musicxml: 'MusicXML (.musicxml)',
  mxl: '压缩 MusicXML (.mxl)',
  abc: 'ABC (.abc)',
  fanqie: '番茄简谱 (.txt)',
  fanqieProject: '番茄简谱项目 (.json)',
  jpwabc: 'JP-Word (.jpwabc)',
}
export const saveTypes = { ...exchange, score: 'NotaScore (.notascore)' }
export type SaveType = keyof typeof saveTypes
export const audioTypes = { mp3: 'MP3 音频 (.mp3)', wav: 'WAV 无损音频 (.wav)' }
export const fileTypes = {
  ...exchange,
  nota: 'NotaScript (.nota)',
  midi: '多轨 MIDI (.mid)',
  ...audioTypes,
  svg: '矢量图 (.svg)',
  score: saveTypes.score,
}
export const extensions = ['.notascore', '.json', '.musicxml', '.xml', '.mxl', '.abc', '.txt', '.jpwabc', '.nota']
export type FileType = keyof typeof fileTypes
export type Payload = string | Uint8Array
export function suffix(kind: FileType) {
  const names: Partial<Record<FileType,string>> = { score: 'notascore', fanqie: 'txt', fanqieProject: 'json', midi: 'mid' }
  return '.' + (names[kind] ?? kind)
}
type Transfer = { warnings: string[]; finish: () => void }

function describe(d: Diagnostic) {
  return [d.line && '第 ' + d.line + ' 行', d.part && '分部 ' + d.part, d.measure && '第 ' + d.measure + ' 小节',
    d.voice && '声部 ' + d.voice, d.message].filter(Boolean).join(' · ')
}
function convert<T>(result: Conversion<T>, accept: (data: T) => void): Transfer {
  if (!result.ok) throw Error(result.errors.map(describe).join('\n'))
  return { warnings: result.warnings.map(describe), finish: () => accept(result.data) }
}

export function prepareScript(text: string, editor: NotaEditorInstance) {
  if (!text.trim()) throw Error('谱码为空')
  if (parseSource(text).snapshot.score.body.Symbols) throw Error('无谱线符号请在 Playground 中编辑')
  return () => {
    editor.load(text)
    // 编辑器收到等价谱码时会保留历史，导入新作品时不能撤销回原谱。
    if (editor.canUndo || editor.canRedo) editor.replaceScore(editor.getScoreJSON())
  }
}

export async function prepareImport(file: File, editor: NotaEditorInstance): Promise<Transfer & { format?: SaveType }> {
  const ext = file.name.split('.').pop()?.toLowerCase()
  if (ext === 'nota') return { warnings: [], finish: prepareScript(await file.text(), editor) }
  const data = new Uint8Array(await file.arrayBuffer())
  if (ext === 'notascore' || ext === 'json') {
    const text = new TextDecoder().decode(data)
    let doc
    try { doc = JSON.parse(text) } catch { throw Error('无法读取 JSON 文件') }
    if (ext === 'notascore' || doc?.format === 'NotaScore') {
      const result = importNotaScore(data, { raw: true })
      if (!result.ok) throw Error(result.errors.map(describe).join('\n'))
      if (!doc.body.Music) throw Error('无谱线符号请在 Playground 中编辑')
      return { format: 'score', warnings: [], finish: () => editor.replaceScore(result.data) }
    }
    if (doc?.body && !('version' in doc)) {
      if (!doc.body.Music) throw Error('请选择包含乐谱的 NotaScore 文件')
      // 原始 JSON 直接交给编辑会话校验，避免大分数经过 JS 往返舍入。
      return { warnings: [], finish: () => editor.replaceScore(text) }
    }
  }
  const formats = await import('@notakit/formats')
  const readers: Record<string, [SaveType, typeof formats.importMXL]> = {
    xml: ['musicxml', formats.importMusicXML], musicxml: ['musicxml', formats.importMusicXML], mxl: ['mxl', formats.importMXL],
    abc: ['abc', formats.importABC], jpwabc: ['jpwabc', formats.importJPWABC], txt: ['fanqie', formats.importFanqie],
    json: ['fanqieProject', formats.importFanqie],
  }
  if (!ext || !Object.hasOwn(readers, ext)) throw Error('不支持此文件类型')
  const [format, read] = readers[ext]
  return { format, ...convert(read(data), score => editor.replaceScore(JSON.stringify(score))) }
}

export function download(filename: string, content: Payload | Blob) {
  const link = document.createElement('a')
  link.href = URL.createObjectURL(content instanceof Blob ? content : new Blob([typeof content === 'string' ? content : new Uint8Array(content)]))
  link.download = filename
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 30000)
}

async function exchangeFile(kind: keyof typeof exchange, editor: NotaEditorInstance): Promise<Conversion<Payload>> {
  const score = editor.getScore()
  const formats = await import('@notakit/formats')
  switch (kind) {
    case 'musicxml': return formats.exportMusicXML(score)
    case 'mxl': return formats.exportMXL(score)
    case 'abc': return formats.exportABC(score)
    case 'fanqie': return formats.exportFanqie(score)
    case 'fanqieProject': return formats.exportFanqieProject(score)
    case 'jpwabc': {
      const result = formats.exportJPWABC(score)
      return result.ok ? { ...result, data: formats.encodeJPWABC(result.data) } : result
    }
  }
}
export async function prepareExport(kind: Exclude<FileType, keyof typeof audioTypes>, editor: NotaEditorInstance, svg: () => Promise<string>): Promise<{data: Payload; warnings: string[]}> {
  const ready = (data: Payload) => ({ warnings: [], data })
  switch (kind) {
    case 'nota': return ready(editor.getSource())
    case 'svg': return ready(await svg())
    case 'midi': {
      const timeline = editor.getPlaybackTimeline()
      const { exportMIDI } = await import('@notakit/formats')
      return { ...ready(exportMIDI(timeline)), warnings: timeline.warnings }
    }
    default: {
      const result = kind === 'score' ? exportNotaScore(editor.getScoreJSON()) : await exchangeFile(kind, editor)
      if (!result.ok) throw Error(result.errors.map(describe).join('\n'))
      return { data: result.data, warnings: result.warnings.map(describe) }
    }
  }
}
