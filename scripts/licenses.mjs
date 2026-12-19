import { execFileSync } from 'node:child_process'
import { copyFileSync, cpSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { dirname, join } from 'node:path'

function uiLicenses(output) {
  copyFileSync('node_modules/vue/LICENSE', join(output, 'Vue.txt'))
  copyFileSync('node_modules/@lucide/vue/LICENSE', join(output, 'Lucide.txt'))
  copyFileSync('node_modules/interestfor/LICENSE', join(output, 'interestfor.txt'))
  copyFileSync('node_modules/@oddbird/popover-polyfill/LICENSE', join(output, 'popover-polyfill.txt'))
}

export function packageLicenses(outDir, isVue) {
  const output = join(outDir, 'licenses')
  cpSync('.generated/public/licenses/rust', join(output, 'rust'), { recursive: true })
  for (const file of ['Bravura.txt', 'Tinos.txt', 'Dolce.txt'])
    copyFileSync(join('licenses', file), join(output, file))
  if (isVue) uiLicenses(output)
}

// 站点还包含格式转换器和音色。saxes 6.0.0 的 npm 包未附 LICENSE，原文取自
// https://github.com/lddubeau/saxes/blob/v6.0.0/LICENSE
if (import.meta.main) {
  const output = 'dist/licenses'
  for (const file of ['LICENSE', 'THIRD_PARTY.md']) copyFileSync(file, join('dist', file))
  cpSync('licenses', output, { recursive: true })
  uiLicenses(output)
  for (const file of ['native', 'README.md', 'index.ts', 'polyphone-worker.js'])
    cpSync(join('polyphone', file), join(output, 'polyphone/source', file), { recursive: true })
  copyFileSync('node_modules/@breezystack/lamejs/LICENSE', join(output, 'lamejs.txt'))
  copyFileSync('node_modules/fflate/LICENSE', join(output, 'fflate.txt'))
  const saxes = createRequire(import.meta.url).resolve('saxes')
  const xmlchars = createRequire(saxes).resolve('xmlchars/package.json')
  copyFileSync(join(dirname(xmlchars), 'LICENSE'), join(output, 'xmlchars.txt'))
}

export function bundleLicenses(output, target) {
  // 收集实际 WASM 依赖树中的许可，包括宏和编译依赖。双许可时选用 MIT。
  const metadata = execFileSync('cargo', [
    'metadata', '--locked', '--manifest-path', 'nota-core/Cargo.toml',
    '--format-version', '1', '--filter-platform', target,
  ], { encoding: 'utf8', maxBuffer: 8 * 1024 * 1024 })
  const inventory = []
  for (const pkg of JSON.parse(metadata).packages) {
    if (!pkg.source) continue
    const name = pkg.name + '-' + pkg.version
    const folder = dirname(pkg.manifest_path)
    const files = readdirSync(folder).filter(f => /^LICENSE($|-MIT|-UNICODE|-WHATWG)|^NOTICE/.test(f))
    if (!files.length) throw Error('需要检查依赖许可 ' + name)
    const dest = join(output, 'rust', name)
    mkdirSync(dest, { recursive: true })
    for (const file of files) copyFileSync(join(folder, file), join(dest, file + '.txt'))
    inventory.push(name + '  ' + pkg.license)
  }
  writeFileSync(join(output, 'rust', 'packages.txt'), inventory.join('\n') + '\n')
}
