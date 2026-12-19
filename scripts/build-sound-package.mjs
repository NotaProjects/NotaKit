import { cpSync, writeFileSync } from 'node:fs'
import { packageVersion } from './version.ts'

const name = process.argv[2]
if (!['polyphone', 'audio-resources'].includes(name)) throw Error('未知音频包')
const engine = name === 'polyphone'
const out = '.generated/' + name + '/'
const pkg = {
  name: '@notakit/' + name, ...packageVersion, type: 'module', sideEffects: false,
  license: engine ? 'GPL-3.0-or-later' : 'Apache-2.0',
  types: './index.d.ts', exports: { '.': { types: './index.d.ts', import: './index.js' } },
  peerDependencies: { '@notakit/audio': '*' },
}
writeFileSync(out + 'package.json', JSON.stringify(pkg, null, 2) + '\n')
cpSync(name + '/README.md', out + 'README.md')
if (engine) {
  for (const f of ['polyphone-worker.js', 'engine.mjs', 'native', 'index.ts']) cpSync(name + '/' + f, out + f, { recursive: true })
  cpSync('licenses/polyphone', out + 'licenses', { recursive: true })
} else cpSync('LICENSE', out + 'LICENSE')
