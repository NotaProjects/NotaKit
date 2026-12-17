import { native, SourceError } from '../notation/reader.js'
import type { NotaScore } from './input.js'

export interface TimingIssue {
  kind: string
  /** 从 1 开始的小节序号，measure 为模型 ID。 */
  bar?: number
  measure: number
  voice?: number | null
  event?: number | null
  group?: number | null
  mark?: number | null
  difference?: { num: number; den: number } | null
  message: string
}

export type ScriptReport =
  | { valid: true; issues: TimingIssue[] }
  | { valid: false; error: { message: string; line?: number; column?: number; offset?: number } }

export function scriptApi(
  load: () => Promise<void>,
  parse: (source: string) => string,
  write: (json: string) => string,
  check: (input: string, json: boolean) => string,
) {
  async function validate(input: string | NotaScore): Promise<ScriptReport> {
    await load()
    try {
      const raw = typeof input === 'string'
        ? native(() => check(input, false), input)
        : native(() => check(JSON.stringify(input), true))
      return { valid: true, issues: JSON.parse(raw) }
    } catch (e) {
      if (e instanceof SourceError) {
        const { message, line, column, offset } = e
        return { valid: false, error: { message, line, column, offset } }
      }
      return { valid: false, error: { message: e instanceof Error ? e.message : String(e) } }
    }
  }
  return {
    async parseScript(source: string): Promise<NotaScore> {
      await load()
      return JSON.parse(native(() => parse(source), source))
    },
    async writeScript(score: NotaScore): Promise<string> {
      await load()
      return native(() => write(JSON.stringify(score)))
    },
    validateScript: (source: string) => validate(source),
    validateScore: (score: NotaScore) => validate(score),
  }
}
