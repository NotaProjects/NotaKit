import { readFile } from 'node:fs/promises'
import init from '@engine/nota_wasm'
import { openEditor, type EditorOptions, type HeadlessEditor, type NotaScore } from './controller'

export type * from './controller'
export { SourceError } from './controller'

let pending: Promise<void> | undefined
export async function createEditor(input: string | NotaScore = '[nota]', options?: EditorOptions): Promise<HeadlessEditor> {
  await (pending ??= readFile(new URL('./assets/nota_wasm_bg.wasm', import.meta.url))
    .then(bytes => init({ module_or_path: bytes })).then(() => {}).catch(error => {
      pending = undefined
      throw error
    }))
  return openEditor(input, options)
}
