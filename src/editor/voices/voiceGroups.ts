import type { NotaEditorInstance } from '../api'

export function voiceGroups(editor: NotaEditorInstance) {
  const rows = editor.getStructure(0)
  const staves = editor.getStaves()
  return staves.map(staff => {
    const members = rows.filter(row => row.staff === staff.id && row.lane !== undefined)
    const staffName = staff.label.replace(/^s(\d+)$/, '谱表$1')
    const label = staves.length > 1 && members.length > 1 ? staffName : ''
    const buttons = members.map(row => {
      const voice = row.voiceLabel.replace(/^v(\d+)$/, '声部$1')
      const single = members.length === 1 && staves.length > 1
      const text = single ? staffName : voice
      const name = single && row.lane === staff.name + '/' ? staffName : [staves.length > 1 ? staffName : '', voice].filter(Boolean).join(' · ')
      return { key: row.lane!, text, name }
    })
    return { id: staff.id, label, buttons }
  })
}
