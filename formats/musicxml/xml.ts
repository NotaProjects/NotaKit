import { SaxesParser } from 'saxes'
import { supported, check, type Report } from '../core/diagnostics.js'
import { decode } from '../shared/decode.js'

export class Element {
  name: string
  attrs: Record<string, string>
  text = ''
  children: Element[] = []
  line: number
  constructor(name: string, attrs: Record<string, string>, line: number) {
    this.name = name
    this.attrs = attrs
    this.line = line
  }
  all(name: string) {
    return this.children.filter((c) => c.name === name)
  }
  get(name: string) {
    return this.children.find((c) => c.name === name)
  }
  value(name: string) {
    return this.get(name)?.text.trim() ?? ''
  }
}
export function parseXML(input: string | Uint8Array, r: Report) {
  r.code = 'invalid-xml'
  const parser = new SaxesParser()
  const root = new Element('', {}, 0),
    stack = [root]
  let nodes = 0
  parser.on('doctype', (d) => supported(!d.includes('['), '不支持 XML 内部实体声明'))
  parser.on('opentag', (tag) => {
    check(stack.length <= 128 && ++nodes <= 400000, 'XML 层级过深或节点过多')
    const node = new Element(tag.name, tag.attributes, parser.line)
    stack.at(-1)!.children.push(node)
    stack.push(node)
  })
  parser.on('closetag', () => {
    stack.pop()
  })
  const append = (text: string) => {
    stack.at(-1)!.text += text
  }
  parser.on('text', append)
  parser.on('cdata', append)
  try {
    parser.write(decode(input)).close()
  } catch (e) {
    r.location = { line: parser.line }
    throw e
  }
  r.code = 'invalid-input'
  return root.children[0]
}
export function escapeXML(s: string) {
  check(!/[\x00-\x08\x0b\x0c\x0e-\x1f]/.test(s), 'XML 中不能包含控制字符')
  return s.replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;').replaceAll('"', '&quot;')
}
