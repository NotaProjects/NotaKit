// 只决定提示文案。快捷键监听仍同时接受 Meta 与 Control。
const platform = typeof navigator === 'undefined' ? '' : navigator.platform || navigator.userAgent
const apple = /Mac|iPad|iPhone|iPod/i.test(platform)
const command = (key: string, shift = false) => (apple ? (shift ? '⇧⌘' : '⌘') : (shift ? 'Ctrl+Shift+' : 'Ctrl+')) + key
const shifted = (key: string) => (apple ? '⇧' : 'Shift+') + key
export const shortcuts = {
  command,
  shifted,
  modifier: apple ? '⌘' : 'Ctrl',
  shift: apple ? '⇧' : 'Shift',
  undo: command('Z'),
  redo: command('Z', true),
  backspace: apple ? '⌫' : 'Backspace',
  chord: shifted('A–G'),
  apply: apple ? '⌘↵' : 'Ctrl+Enter',
} as const
