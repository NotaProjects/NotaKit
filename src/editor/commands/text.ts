import type { Editor } from '../../core/edit'
import type { Fragment, View } from '../../engine/layout'
import { element } from '../../engine/svg'
import type { NotaEditorOptions } from '../useNotaEditor'

const fields = { title: '标题', subtitle: '副标题', lyricist: '作词', composer: '作曲', arranger: '编曲', credit: '署名' }

// 只给交互副本增加命中区，打印与导出仍使用原场景。
export function bindText(svg: SVGSVGElement, fragment: Fragment, editor: Editor, view: View,
  lyrics: (index: number, verse: number) => void, edit?: NotaEditorOptions['onEditText']) {
  const nodes = svg.querySelectorAll('*')
  const indices = new Map(fragment.timeline.items.filter(t => !editor.state.lane || t.lane === editor.state.lane)
    .map(t => [t.note.id, t.index]))
  const header = editor.score.snapshot.score
  const keys = new Set(Object.keys(fields) as (keyof typeof fields)[])
  for (const { id, el, hdr, ink } of fragment.hits) {
    if (!ink || el < 0) continue
    let activate: () => void
    let label: string
    let lyric: string | undefined
    if (id?.kind === 'syllable' && id.id !== undefined) {
      const index = indices.get(id.id)
      if (index === undefined) continue
      // 简谱场景从 0 编段，五线谱与对照谱从 1 编段。
      const verse = (id.verse ?? 0) + Number(view === 'original')
      label = '编辑歌词第 ' + verse + ' 段'
      lyric = id.id + '-' + verse
      if (!fragment.timeline.items[index].note.lyrics[verse - 1]) nodes[el]?.setAttribute('visibility', 'hidden')
      activate = () => lyrics(index, verse)
    } else if (id?.kind === 'header' || hdr === 'hdr') {
      if (!edit) continue
      const text = nodes[el]?.textContent?.trim()
      const field = [...keys].find(key => header[key] && (text === header[key] || text === fields[key] + '：' + header[key]))
      if (!field) continue
      keys.delete(field)
      label = '编辑' + fields[field]
      activate = () => edit({ field, label: fields[field], anchor: box.getBoundingClientRect() })
    } else continue
    const [x, y, right, bottom] = ink
    const box = element('rect', { x, y, width: right - x, height: bottom - y,
      fill: 'transparent', class: 'signature', role: 'button', tabindex: 0, 'aria-label': label })
    if (lyric) box.dataset.lyric = lyric
    box.onpointerdown = e => {
      if (lyric) e.preventDefault()
      e.stopPropagation()
    }
    box.onclick = activate
    box.onkeydown = e => {
      if (e.key !== 'Enter' && e.key !== ' ') return
      e.preventDefault()
      activate()
    }
    svg.append(box)
  }
}
