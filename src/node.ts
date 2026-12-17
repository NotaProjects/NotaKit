import { readFile } from 'node:fs/promises'
import init, { render_svg } from '@engine/nota_node'
import { encodeInput, renderInput, type RenderInput, type RenderOptions } from './engine/input.js'

export { SourceError } from './notation/reader.js'
export type { FontRole, PrintFont, PrintFonts, PageOptions, Paper, LayoutOptions, NotaScore, Pagination, RenderInput, RenderOptions } from './engine/input.js'
export type { Display } from './notation/types.js'

let pending: Promise<void> | undefined
export function loadEngine() {
  return pending ??= readFile(new URL('./assets/nota_node_bg.wasm', import.meta.url))
    .then(async bytes => { await init({ module_or_path: bytes }) })
    .catch(error => {
      pending = undefined
      throw error
    })
}

export async function renderSvg(input: RenderInput, options: RenderOptions = {}): Promise<string> {
  await loadEngine()
  return renderInput(encodeInput(input), options, render_svg)
}

import { parse_script, write_script, check_script } from '@engine/nota_node'
import { scriptApi } from './engine/script.js'
export type { ScriptReport, TimingIssue } from './engine/script.js'
export const { parseScript, writeScript, validateScript, validateScore } =
  scriptApi(loadEngine, parse_script, write_script, check_script)

import { playback_timeline } from '@engine/nota_node'
import { playbackApi } from './engine/playback.js'
export type * from './engine/performance.js'
export const buildPlaybackTimeline = playbackApi(loadEngine, playback_timeline)
