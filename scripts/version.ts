import { execFileSync } from 'node:child_process'

const git = (...args: string[]) => execFileSync('git', args, { encoding: 'utf8' }).trim()
const releaseTag = /^v?((?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)(?:-(?:beta|rc)\.(?:0|[1-9]\d*))?)$/
const numeric = new Intl.Collator('en', { numeric: true })

function latestTag(filter: '--points-at' | '--merged') {
  const tags = git('tag', filter, 'HEAD').split('\n').filter(tag => releaseTag.test(tag))
  return tags.filter(tag => filter === '--points-at' || !tag.includes('-')).sort((a, b) => {
    const [baseA, preA] = a.replace(/^v/, '').split('-')
    const [baseB, preB] = b.replace(/^v/, '').split('-')
    const order = numeric.compare(baseB, baseA)
    if (order) return order
    // 同一版本优先正式版，其次 rc、beta。序号按数值比较。
    if (!preA || !preB) return Number(!!preA) - Number(!!preB)
    return numeric.compare(preB, preA)
  })[0]
}

function taggedVersion() {
  if (process.env.GITHUB_REF_TYPE === 'tag') {
    const tag = process.env.GITHUB_REF_NAME ?? ''
    const match = releaseTag.exec(tag)
    if (!match) throw Error(`无效的发布标签 ${tag}，请使用 v1.2.3、v1.2.3-beta.1 或 v1.2.3-rc.1`)
    return match[1]
  }
  return latestTag('--points-at')?.replace(/^v/, '')
}

function developmentBase() {
  const previous = latestTag('--merged')
  if (!previous) return '0.0.0'
  const [major, minor, patch] = previous.replace(/^v/, '').split('.').map(Number)
  const messages = git('log', '--format=%B%x00', '--grep=!:', '--grep=^BREAKING[ -]CHANGE:', `refs/tags/${previous}..HEAD`)
  const breaking = messages.split('\0').some(message =>
    /^[a-zA-Z]+(?:\([^)\n]+\))?!:/.test(message.trimStart()) || /^BREAKING[ -]CHANGE:/m.test(message))
  return breaking ? `${major}.${minor + 1}.0` : `${major}.${minor}.${patch + 1}`
}

const gitHead = git('rev-parse', '--verify', 'HEAD')
const shortHash = 'g' + gitHead.slice(0, 7)
const release = taggedVersion()
const version = release ?? `${developmentBase()}-alpha.${shortHash}`
export const buildId = release ? `${release}-${shortHash}` : version
export const packageVersion = { version, gitHead }
export const versionDefines = {
  'import.meta.env.VITE_NOTAKIT_VERSION': JSON.stringify(buildId),
}
