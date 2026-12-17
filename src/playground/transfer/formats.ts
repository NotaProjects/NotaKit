import { Session } from '@engine/nota_wasm'
import type { Conversion, Diagnostic, NotaScore, Score } from '../../../formats/index'

export type TransferFormat = keyof typeof labels
export const labels = {
  musicxml: 'MusicXML',
  mxl: '压缩 MusicXML',
  abc: 'ABC',
  fanqie: '番茄简谱 (.txt)',
  fanqieProject: '番茄简谱项目 (.json)',
  jpwabc: 'JP-Word',
}
export function describe(d: Diagnostic) {
  return [
    d.line && '第 ' + d.line + ' 行',
    d.part && '分部 ' + d.part,
    d.measure && '第 ' + d.measure + ' 小节',
    d.voice && '声部 ' + d.voice,
    d.message,
  ]
    .filter(Boolean)
    .join(' · ')
}

export async function importFile(format: TransferFormat, input: Uint8Array | string): Promise<Conversion<Score>> {
  switch (format) {
    case 'abc':
      return (await import('../../../formats/abc')).importABC(input)
    case 'fanqieProject':
    case 'fanqie':
      return (await import('../../../formats/fanqie')).importFanqie(input)
    case 'jpwabc':
      return (await import('../../../formats/jpwabc')).importJPWABC(input)
    case 'musicxml':
      return (await import('../../../formats/musicxml')).importMusicXML(input)
    case 'mxl': {
      if (typeof input === 'string') throw Error('请打开 .mxl 文件')
      return (await import('../../../formats/mxl')).importMXL(input)
    }
  }
}

// Playground 保存谱码。先在独立会话中检查整谱能否写回，不影响当前作品和撤销历史。
export function toScript(score: Score) {
  const session = new Session('', false)
  try {
    session.replace_score(JSON.stringify(score))
    return session.canonical()
  } finally {
    session.free()
  }
}

export async function exportFile(format: TransferFormat, source: string): Promise<Conversion<string | Uint8Array>> {
  const session = new Session(source, true)
  let score: NotaScore
  try {
    score = JSON.parse(session.score())
  } finally {
    session.free()
  }
  switch (format) {
    case 'abc':
      return (await import('../../../formats/abc')).exportABC(score)
    case 'fanqieProject':
      return (await import('../../../formats/fanqie')).exportFanqieProject(score)
    case 'fanqie':
      return (await import('../../../formats/fanqie')).exportFanqie(score)
    case 'jpwabc': {
      const { exportJPWABC, encodeJPWABC } = await import('../../../formats/jpwabc')
      const result = exportJPWABC(score)
      return result.ok ? { ...result, data: encodeJPWABC(result.data) } : result
    }
    case 'musicxml':
      return (await import('../../../formats/musicxml')).exportMusicXML(score)
    case 'mxl':
      return (await import('../../../formats/mxl')).exportMXL(score)
  }
}
