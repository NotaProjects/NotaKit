import { Session } from '@engine/nota_wasm'
import { native, SourceError } from './reader'
import { project } from './timeline'
import type { Score } from '../core/score'
export { native, SourceError }
export type { Header, Sign, Display, Notation } from './types'
export { timeline } from './timeline'

export function readSession(session: Session): Score {
  const snap = JSON.parse(session.snapshot())
  const result = project(snap, '', [])
  try {
    result.source = session.canonical()
    result.notation.explicit = result.source.startsWith('[')
  } catch (e) {
    result.sourceError = String(e)
  }
  try {
    result.order = Array.from(session.order())
  } catch (e) {
    result.orderError = String(e)
  }
  return result
}
export function parseSource(source: string): Score {
  const session = native(() => new Session(source, true), source)
  try {
    return readSession(session)
  } finally {
    session.free()
  }
}
export function writeSource(score: Score) {
  if (score.sourceError) throw Error(score.sourceError)
  return score.source
}
export function playOrder(score: Score) {
  if (score.orderError) throw Error(score.orderError)
  return score.order
}
