export type Format = 'abc' | 'fanqie' | 'jpwabc' | 'musicxml' | 'mxl' | 'notascore'
export interface Location {
  line?: number
  measure?: number
  part?: string
  voice?: string
}
export interface Diagnostic extends Location {
  format: Format
  severity: 'warning' | 'error'
  code: 'unsupported' | 'invalid-input' | 'conversion-loss' | 'invalid-archive' | 'invalid-xml'
  message: string
}
export type Conversion<T> =
  | { ok: true; data: T; warnings: Diagnostic[]; errors: [] }
  | { ok: false; data: null; warnings: Diagnostic[]; errors: Diagnostic[] }
export class Unsupported extends Error {}
export function supported(ok: unknown, message: string): asserts ok {
  if (!ok) throw new Unsupported(message)
}
export class Report {
  location: Location = {}
  private seen = new Set<string>()
  warnings: Diagnostic[] = []
  code: Diagnostic['code'] = 'invalid-input'
  warn(message: string) {
    if (this.seen.has(message)) return
    this.seen.add(message)
    this.warnings.push({
      format: this.format,
      severity: 'warning',
      code: 'conversion-loss',
      message,
      ...this.location,
    })
  }
  format: Format
  constructor(format: Format) {
    this.format = format
  }
}
export function convert<T>(format: Format, run: (r: Report) => T): Conversion<T> {
  const r = new Report(format)
  try {
    const result = run(r)

    return { ok: true, data: result, warnings: r.warnings, errors: [] }
  } catch (e) {
    const message = e instanceof Error ? e.message : String(e)
    const code = e instanceof Unsupported ? 'unsupported' : r.code
    return {
      ok: false,
      data: null,
      warnings: r.warnings,
      errors: [{ format, severity: 'error', code, message, ...r.location }],
    }
  }
}

export function check(ok: unknown, msg: string): asserts ok {
  if (!ok) throw Error(msg)
}
