// 排版、量字、字形和字体均取自本仓库。
import { execFileSync } from 'node:child_process'
import { copyFileSync, existsSync, mkdirSync, readFileSync } from 'node:fs'
import { resolve } from 'node:path'
import { gzipSync } from 'node:zlib'
import { bundleLicenses } from './licenses.mjs'

const output = '.generated'
const run = (cmd, ...args) => execFileSync(cmd, args, { stdio: 'inherit' })
const read = path => readFileSync(path, 'utf8')
mkdirSync(output, { recursive: true })

const local = resolve('.cache/toolchain')
if (existsSync(local + '/cargo/bin/cargo')) {
  process.env.CARGO_HOME = local + '/cargo'
  process.env.RUSTUP_HOME = local + '/rustup'
  process.env.PATH = local + '/cargo/bin:' + process.env.PATH
}
const version = read('nota-core/Cargo.lock').match(/name = "wasm-bindgen"\s+version = "([^"]+)"/)[1]
if (execFileSync('wasm-bindgen', ['--version'], { encoding: 'utf8' }).trim() !== 'wasm-bindgen ' + version)
  throw Error('请安装 wasm-bindgen-cli ' + version)

const target = 'wasm32-unknown-unknown'
// Node 版把字体和字形表编入独立 WASM，浏览器版继续复用页面的字体资源。
for (const name of ['nota_wasm', 'nota_node']) {
  const features = name === 'nota_node' ? ['--no-default-features'] : []
  run('cargo', 'build', '--locked', '--manifest-path', 'nota-core/Cargo.toml',
    '-p', 'nota-wasm', '--release', '--target', target, ...features)
  run('wasm-bindgen', 'nota-core/target/' + target + '/release/nota_wasm.wasm',
    '--target', 'web', '--remove-name-section', '--remove-producers-section', '--out-dir', output, '--out-name', name)
  const wasm = readFileSync(output + '/' + name + '_bg.wasm')
  console.log(name, '(bytes)', wasm.length, 'gzip', gzipSync(wasm).length)
}
for (const name of ['Bravura.woff2', 'bravura_metadata.json', 'BravuraText.otf', 'Tinos-Regular.woff2', 'Tinos-Bold.woff2'])
  copyFileSync('nota-core/scene/assets/' + name, output + '/' + name)
bundleLicenses(output + '/public/licenses', target)
