import init, { Engine } from '@engine/nota_wasm'
import { browserMeasure } from './measure.browser'
import metadataUrl from '@engine/bravura_metadata.json?url'
import wasmUrl from '@engine/nota_wasm_bg.wasm?url'
import { loadFonts } from './fonts'

const weight = (bold: boolean) => bold ? 'bold' : 'normal'
const style = (italic: boolean) => italic ? 'italic' : 'normal'

// Dolce layout/rustlayout.ts 的浏览器量字接口，数组末项为总宽度。
const measure = {
  glyph(text: string, family: string, size: number, bold: boolean, features: string, italic: boolean) {
    const m = browserMeasure.glyph(text, family, size, weight(bold), features?.split(','), style(italic))
    return Float64Array.of(m.width, m.bbox.left, m.bbox.top, m.bbox.right, m.bbox.bottom)
  },
  positions(text: string, family: string, size: number, bold: boolean, features: string) {
    const p = browserMeasure.positions(text, family, size, weight(bold), features ? features.split(',') : [])
    return Float64Array.of(...p.xs, p.width)
  },
  fontMetrics(family: string, size: number, bold: boolean, italic: boolean) {
    const m = browserMeasure.fontMetrics(family, size, weight(bold), style(italic))
    return Float64Array.of(m.ascent, m.descent)
  },
  pathBounds(path: string) {
    const r = browserMeasure.pathBounds(path)
    return Float64Array.of(r.left, r.top, r.right, r.bottom)
  },
}

let wasm: Promise<void> | undefined
export function loadWasm() {
  return wasm ??= init({ module_or_path: wasmUrl }).then(() => {}).catch(error => {
    wasm = undefined
    throw error
  })
}

async function start() {
  const [metadata] = await Promise.all([
    fetch(metadataUrl).then(res => {
      if (!res.ok) throw Error('无法加载 Bravura 字形信息')
      return res.text()
    }),
    loadWasm(),
    loadFonts(),
  ])
  engine = new Engine(measure, metadata)
}

let engine: Engine | undefined
export function getEngine() {
  if (!engine) throw Error('制谱引擎尚未加载')
  return engine
}

let pending: Promise<void> | undefined
export function loadEngine() {
  return pending ??= start().catch(error => {
    pending = undefined
    throw error
  })
}
