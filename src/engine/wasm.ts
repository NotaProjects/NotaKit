import init from '@engine/nota_wasm'
import wasmUrl from '@engine/nota_wasm_bg.wasm?url'

let wasm: Promise<void> | undefined
export function loadWasm() {
  return wasm ??= init({ module_or_path: wasmUrl }).then(() => {}).catch(error => {
    wasm = undefined
    throw error
  })
}
