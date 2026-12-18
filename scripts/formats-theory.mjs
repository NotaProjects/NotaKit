import { execFileSync } from 'node:child_process'
import { writeFileSync } from 'node:fs'

const data = JSON.parse(execFileSync('cargo', [
  'run', '--quiet', '--locked', '--manifest-path', 'nota-core/Cargo.toml',
  '-p', 'nota-score', '--example', 'theory',
], { encoding: 'utf8' }))
const rows = values => '[\n' + values.map(row => '  ' + JSON.stringify(row) + ',').join('\n') + '\n]'
writeFileSync('formats/core/tables.ts', `// 由 pnpm generate:theory 从 nota-score 生成。
export const steps = '${data.steps}'
export const maxBeats = ${data.maxBeats}
export const signatures = ${rows(data.keys)}
export const lengths = ${rows(data.lengths)}
`)
