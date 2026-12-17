// 仅用于操作栏预览。
// 散板取“散”的前三笔，直接绘制以免导出后依赖系统中文字形。
export const sanban = [
  'M2 14 H21 V16 H2 Z',
  'M5 8 L9 7 V23 L5 24 Z',
  'M13.1 6.8 L17.6 5.8 V16 C17.6 24.6 15.5 30 8 34.1 L7.2 33 C12.4 28.6 13.1 23 13.1 16 Z',
].join(' ')
export const timeDigits = (value: string) =>
  [...value].map(c => String.fromCharCode(c === '+' ? 0xe08c : 0xe080 + Number(c))).join('')
