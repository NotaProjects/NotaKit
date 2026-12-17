import bravura from '@engine/Bravura.woff2?url'
import chordSymbols from '@engine/BravuraText.otf?url'
import regular from '@engine/Tinos-Regular.woff2?url'
import bold from '@engine/Tinos-Bold.woff2?url'
import bravuraLicense from '../../licenses/Bravura.txt?raw'
import tinosLicense from '../../licenses/Tinos.txt?raw'

const assets = [
  { family: 'Bravura', weight: '400', url: bravura, license: bravuraLicense },
  { family: 'Bravura Text', weight: '400', url: chordSymbols, type: 'font/otf', license: bravuraLicense },
  { family: 'NotaTinos', weight: '400', url: regular, license: tinosLicense },
  { family: 'NotaTinos', weight: '700', url: bold, license: tinosLicense },
]

async function readFont(asset: (typeof assets)[number]) {
  const { family, weight, url } = asset
  const res = await fetch(url)
  if (!res.ok) throw Error(`无法加载字体 ${family} ${weight}`)
  const bytes = await res.arrayBuffer()
  const face = await new FontFace(family, bytes, { weight }).load()
  return { ...asset, face, blob: new Blob([bytes], { type: asset.type ?? 'font/woff2' }) }
}

async function registerFonts() {
  const fonts = await Promise.all(assets.map(readFont))
  for (const font of fonts) document.fonts.add(font.face)
  await document.fonts.ready
  return fonts
}

let pending: ReturnType<typeof registerFonts> | undefined

// 量字、屏幕、打印和独立 SVG 共用同一份字库。导出时无需再次联网。
export function loadFonts() {
  return pending ??= registerFonts().catch(error => {
    pending = undefined
    throw error
  })
}

function dataUrl(blob: Blob) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader()
    reader.onload = () => resolve(String(reader.result))
    reader.onerror = () => reject(reader.error)
    reader.readAsDataURL(blob)
  })
}

export async function embeddedFonts(svg: SVGSVGElement) {
  const used = new Set<string>()
  for (const text of svg.querySelectorAll('text[font-family]')) {
    const family = text.getAttribute('font-family')!.split(',')[0].trim()
    const weight = text.getAttribute('font-weight')
    used.add(family + (weight === 'bold' || weight === '700' ? '700' : '400'))
  }

  const rules: string[] = []
  const licenses = new Set<string>()
  for (const { family, weight, blob, license } of await loadFonts()) {
    if (!used.has(family + weight)) continue
    const src = await dataUrl(blob)
    rules.push(`@font-face{font-family:"${family}";font-weight:${weight};src:url("${src}")}`)
    licenses.add(license)
  }
  return { css: rules.join('\n'), license: [...licenses].join('\n\n') }
}
