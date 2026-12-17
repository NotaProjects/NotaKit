export class SourceError extends SyntaxError {
  readonly line: number
  readonly column: number
  constructor(
    public readonly source: string,
    public readonly offset: number,
    reason: string
  ) {
    const rows = source.slice(0, offset).split(/\r\n?|\n/)
    const column = [...rows.at(-1)!].length + 1
    super('第 ' + rows.length + ' 行，第 ' + column + ' 列 · ' + reason)
    this.line = rows.length
    this.column = column
  }
}

export function native<T>(operation: () => T, source?: string): T {
  try {
    return operation()
  } catch (e) {
    if (e instanceof Error) throw e
    if (source !== undefined && String(e).startsWith('{')) {
      const { message, offset } = JSON.parse(String(e))
      throw new SourceError(source, offset, message)
    }
    throw Error(String(e))
  }
}
