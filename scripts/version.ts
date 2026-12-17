import { execFileSync } from 'node:child_process'

export const gitHead = execFileSync('git', ['rev-parse', '--verify', 'HEAD'], { encoding: 'utf8' }).trim()
export const version = `0.0.0-g${gitHead.slice(0, 7)}`
export const versionDefines = {
  'import.meta.env.VITE_NOTAKIT_VERSION': JSON.stringify(version),
}
