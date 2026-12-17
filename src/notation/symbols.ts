const dynamics: Record<string, number> = {
  pppp: 0xe529,
  ppp: 0xe52a,
  pp: 0xe52b,
  p: 0xe520,
  mp: 0xe52c,
  mf: 0xe52d,
  f: 0xe522,
  ff: 0xe52f,
  fff: 0xe530,
  ffff: 0xe531,
  fp: 0xe534,
  fz: 0xe535,
  sf: 0xe536,
  sfz: 0xe539,
  sffz: 0xe53b,
  rfz: 0xe53d,
}
export const dynamicsGlyph = (s: string) => String.fromCharCode(dynamics[s])
