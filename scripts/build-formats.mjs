import { copyFileSync, readFileSync, writeFileSync } from 'node:fs'
import { packageVersion } from './version.ts'

const {
  devDependencies: { fflate, saxes },
  license,
} = JSON.parse(readFileSync('package.json', 'utf8'))
const exports = Object.fromEntries(
  ['index', 'abc', 'fanqie', 'jpwabc', 'musicxml', 'mxl', 'midi', 'notascore'].map((name) => [
    name === 'index' ? '.' : './' + name,
    { types: './' + name + '.d.ts', import: './' + name + '.js' },
  ]),
)
const pkg = {
  name: '@notakit/formats',
  ...packageVersion,
  license,
  type: 'module',
  sideEffects: false,
  exports,
  dependencies: { fflate, saxes },
}
writeFileSync('.generated/formats/package.json', JSON.stringify(pkg, null, 2) + '\n')
copyFileSync('LICENSE', '.generated/formats/LICENSE')
copyFileSync('licenses/Dolce.txt', '.generated/formats/Dolce.txt')
copyFileSync('docs/formats.md', '.generated/formats/README.md')
