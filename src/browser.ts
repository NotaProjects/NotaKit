export { renderSvg } from './engine/render'
export type { FontRole, PrintFont, PrintFonts, PageOptions, Paper, LayoutOptions, NotaScore, Pagination, RenderInput, RenderOptions } from './engine/input'
export { SourceError } from './notation/reader'
export type { Display } from './notation/types'
import { loadEngine } from './engine/host'
export { loadEngine }

import { parse_script, write_script, check_script } from '@engine/nota_wasm'
import { scriptApi } from './engine/script.js'
export type { ScriptReport, TimingIssue } from './engine/script.js'
export const { parseScript, writeScript, validateScript, validateScore } =
  scriptApi(loadEngine, parse_script, write_script, check_script)
export type * from './engine/performance'
export { buildPlaybackTimeline } from './engine/browserPlayback'
