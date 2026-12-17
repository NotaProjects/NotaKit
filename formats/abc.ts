import { convert } from './core/diagnostics.js'
import type { NotaScore } from './core/model.js'
import { read } from './abc/reader.js'
import { write } from './abc/writer.js'

export const importABC = (input: string | Uint8Array) => convert('abc', (r) => read(input, r))

export const exportABC = (score: NotaScore) => convert('abc', (r) => write(score, r))
