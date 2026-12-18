import type { Target } from './geometry'

export function ledgerLines(line: number) {
  const offsets: number[] = []
  // 以符头为原点，每步为半个线距。上、下边线的谱位分别为 0、8。
  const outside = Math.max(-line, line - 8)
  for (let distance = 2; distance <= outside; distance += 2) {
    offsets.push((line < 0 ? 1 : -1) * (outside - distance))
  }
  return offsets
}

export function previewLayer() {
  const layer = document.createElement('canvas')
  layer.className = 'pitch-preview'
  layer.ariaHidden = 'true'
  return layer
}

// 只在抓取时读取几何信息。独立画布覆盖可见谱面的一个音列，避免重绘整份 SVG。
export function pitchPreview(layer: HTMLCanvasElement, target: Target, note: number, matrix: DOMMatrix, staffY: number, step: number) {
  const screen = layer.parentElement!
  const area = screen.parentElement!
  const box = screen.getBoundingClientRect()
  const edge = area.getBoundingClientRect().top + area.clientTop
  const top = Math.max(0, edge)
  const height = Math.min(window.innerHeight, edge + area.clientHeight) - top
  if (height <= 0) return
  const color = getComputedStyle(layer).color
  // 同一和弦的符头与命中数据按绘制顺序对应，保留所选音的横向错位和符头样式。
  const index = target.heads?.findIndex(h => h.id === note) ?? -1
  const x = target.heads?.[index]?.x ?? target.x
  const glyph = target.group.querySelectorAll('text')[index]?.textContent || '\uE0A4'
  const width = step * 8
  layer.style.left = matrix.e + x * matrix.a - box.left - width / 2 + 'px'
  layer.style.top = top - box.top + 'px'
  layer.style.width = width + 'px'
  layer.style.height = height + 'px'
  layer.width = Math.ceil(width * window.devicePixelRatio)
  layer.height = Math.ceil(height * window.devicePixelRatio)
  const painter = layer.getContext('2d')!
  painter.scale(layer.width / 8, layer.height * step / height)
  painter.fillStyle = color

  function show(line: number, alter: number) {
    layer.style.transform = 'none'
    painter.clearRect(0, 0, 8, height / step)
    painter.save()
    painter.translate(4, (staffY - top) / step + line)
    painter.beginPath()
    painter.arc(0, 0, 2, 0, 2 * Math.PI)
    painter.globalAlpha = .16
    painter.fill()
    painter.globalAlpha = 1
    for (const dy of ledgerLines(line)) painter.fillRect(-1.8, dy - .15, 3.6, .3)
    painter.font = '8px Bravura'
    painter.textAlign = 'center'
    painter.fillText(glyph, 0, 0)
    if (alter) {
      painter.font = '7px Bravura'
      painter.textAlign = 'right'
      painter.fillText(alter > 0 ? '\uE262' : '\uE260', -1.9, 0)
    }
    painter.restore()
  }
  return { show, clear: () => { layer.style.transform = '' } }
}
