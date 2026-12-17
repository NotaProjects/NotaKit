import { readFileSync } from 'node:fs'
import { initSync } from '@engine/nota_wasm'

initSync({ module: readFileSync('.generated/nota_wasm_bg.wasm') })
