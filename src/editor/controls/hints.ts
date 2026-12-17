// 只在缺少原生支持时加载，先准备浮层，再启用悬停和键盘聚焦。
export async function prepareHints() {
  if (!Object.hasOwn(HTMLElement.prototype, 'popover')) await import('@oddbird/popover-polyfill')
  if (!('interestForElement' in HTMLButtonElement.prototype)) await import('interestfor')
}

// 不支持 CSS 锚点定位时，按按钮在视口内的位置放置浮层。
export function positionHint(button: HTMLElement, tip: HTMLElement) {
  if (CSS.supports('position-area: top') && CSS.supports('position-try-fallbacks: flip-block')) return
  const rect = button.getBoundingClientRect()
  const { width, height } = tip.getBoundingClientRect()
  const left = Math.min(innerWidth - width - 8, rect.left + (rect.width - width) / 2)
  tip.style.left = Math.max(8, left) + 'px'
  tip.style.top = (rect.top >= height + 12 ? rect.top - height - 6 : rect.bottom + 6) + 'px'
}
