import { convert } from './core/diagnostics.js'
import type { NotaScore } from './core/model.js'
import { readXML } from './musicxml/reader.js'
import { writeXML } from './musicxml/writer.js'

export const importMusicXML = (input: string | Uint8Array) => convert('musicxml', (r) => readXML(input, r))

export const exportMusicXML = (score: NotaScore) => convert('musicxml', (r) => writeXML(score, r))

export { readXML, writeXML }
