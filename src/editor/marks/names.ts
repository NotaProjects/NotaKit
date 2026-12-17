const targets: Record<string, string[]> = {
  segno: ['Segno 名称'],
  coda: ['Coda 名称'],
  toCoda: ['Coda 名称'],
  ds: ['Segno 名称'],
  dsAlFine: ['Segno 名称'],
  dcAlCoda: ['Coda 名称'],
  dsAlCoda: ['Segno 名称', 'Coda 名称'],
}
export function nameFields(key: string) {
  return targets[key] ?? []
}
export function readNames(values: string[], size: number) {
  const names = Array.from({ length: size }, (_, i) => values[i]?.trim() ?? '')
  if (!names.some(Boolean)) return []
  if (names.some(n => !n)) throw Error('请同时填写 Segno 和 Coda 名称，或全部留空')
  if (names.some(n => /[\s(),"{}[\]]/.test(n))) throw Error('名称不能包含空格、逗号、引号或括号')
  return names
}
