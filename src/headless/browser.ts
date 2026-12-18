import { loadWasm } from '../engine/wasm'
import { openEditor, type EditorOptions, type HeadlessEditor, type NotaScore } from './controller'

export type * from './controller'
export { SourceError } from './controller'

export async function createEditor(input: string | NotaScore = '[nota]', options?: EditorOptions): Promise<HeadlessEditor> {
  await loadWasm()
  return openEditor(input, options)
}
