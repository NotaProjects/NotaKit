import { copyFileSync, mkdirSync, writeFileSync } from 'node:fs'
import { packageVersion } from './version.ts'

const out = '.generated/audio/'
const pkg = {
  name: '@notakit/audio', ...packageVersion, type: 'module', sideEffects: false,
  license: 'Apache-2.0', types: './audio/index.d.ts',
  exports: {
    '.': { types: './audio/index.d.ts', import: './audio/index.js' },
    './piano': './audio/FluidR3-piano.txt',
  },
}
writeFileSync(out + 'package.json', JSON.stringify(pkg, null, 2) + '\n')
mkdirSync(out + 'licenses', { recursive: true })
for (const file of ['LICENSE', 'THIRD_PARTY.md', 'licenses/Dolce.txt', 'licenses/FluidR3.txt', 'licenses/MS-Basic.txt'])
  copyFileSync(file, out + file)
copyFileSync('src/audio/FluidR3-piano.txt', out + 'audio/FluidR3-piano.txt')
copyFileSync('docs/audio.md', out + 'README.md')
