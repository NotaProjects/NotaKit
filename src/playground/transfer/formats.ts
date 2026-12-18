import { parseScript, writeScript } from '@notakit/core'
import type { Conversion, Diagnostic, NotaScore, Score } from '@notakit/formats'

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
      return (await import('@notakit/formats/abc')).importABC(input)
    case 'fanqieProject':
    case 'fanqie':
      return (await import('@notakit/formats/fanqie')).importFanqie(input)
    case 'jpwabc':
      return (await import('@notakit/formats/jpwabc')).importJPWABC(input)
    case 'musicxml':
      return (await import('@notakit/formats/musicxml')).importMusicXML(input)
    case 'mxl': {
      if (typeof input === 'string') throw Error('请打开 .mxl 文件')
      return (await import('@notakit/formats/mxl')).importMXL(input)
    }
  }
}

// 先用独立的 Core 读写接口检查可表达性，不影响当前作品与撤销历史。
export function toScript(score: Score) {
  return writeScript(score)
}

export async function exportFile(format: TransferFormat, source: string): Promise<Conversion<string | Uint8Array>> {
  const score: NotaScore = await parseScript(source)
  switch (format) {
    case 'abc':
      return (await import('@notakit/formats/abc')).exportABC(score)
    case 'fanqieProject':
      return (await import('@notakit/formats/fanqie')).exportFanqieProject(score)
    case 'fanqie':
      return (await import('@notakit/formats/fanqie')).exportFanqie(score)
    case 'jpwabc': {
      const { exportJPWABC, encodeJPWABC } = await import('@notakit/formats/jpwabc')
      const result = exportJPWABC(score)
      return result.ok ? { ...result, data: encodeJPWABC(result.data) } : result
    }
    case 'musicxml':
      return (await import('@notakit/formats/musicxml')).exportMusicXML(score)
    case 'mxl':
      return (await import('@notakit/formats/mxl')).exportMXL(score)
  }
}
