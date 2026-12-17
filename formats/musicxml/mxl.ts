import { byteLimit as limit } from '../core/limits.js'
import { Unzip, UnzipInflate, strToU8, zipSync } from 'fflate'
import { convert, check } from '../core/diagnostics.js'
import type { NotaScore } from '../core/model.js'
import { readXML } from './reader.js'
import { writeXML } from './writer.js'
import { parseXML } from './xml.js'

const container = 'META-INF/container.xml'
const media = 'application/vnd.recordare.musicxml'
// 只展开容器描述和选中的乐谱。按实际解压字节数限流，不信任 ZIP 声明长度。
function extract(bytes: Uint8Array, name: string) {
  const chunks: Uint8Array[] = []
  let size = 0,
    done = false,
    count = 0
  const unzip = new Unzip((file) => {
    check(++count <= 2048, 'MXL 条目过多')
    if (file.name !== name) return
    check(!done && (!file.originalSize || file.originalSize <= limit), 'MXL 条目重复或过大')
    file.ondata = (error, data, final) => {
      if (error) throw error
      size += data.length
      check(size <= limit, 'MXL 展开超过 16 MiB')
      chunks.push(data)
      done = final
    }
    file.start()
  })
  unzip.register(UnzipInflate)
  check(bytes.length <= limit, 'MXL 文件超过 16 MiB')
  for (let i = 0; i < bytes.length; i += 4096) unzip.push(bytes.subarray(i, i + 4096), i + 4096 >= bytes.length)
  check(done, 'MXL 缺少 ' + name)
  const result = new Uint8Array(size)
  let offset = 0
  for (const chunk of chunks) {
    result.set(chunk, offset)
    offset += chunk.length
  }
  return result
}
export const importMXL = (input: Uint8Array) =>
  convert('mxl', (r) => {
    r.code = 'invalid-archive'
    const root = parseXML(extract(input, container), r)
    r.code = 'invalid-archive'
    const name = root.get('rootfiles')?.get('rootfile')?.attrs['full-path']
    check(root.name === 'container' && name, 'MXL 未指定主乐谱')
    return readXML(extract(input, name), r)
  })
export const exportMXL = (score: NotaScore) =>
  convert('mxl', (r) => {
    const xml = writeXML(score, r)
    const data = zipSync({
      mimetype: [strToU8(media), { level: 0 }],
      [container]: strToU8(
        '<?xml version="1.0" encoding="UTF-8"?><container><rootfiles><rootfile full-path="score.musicxml" media-type="' +
          media +
          '+xml"/></rootfiles></container>',
      ),
      'score.musicxml': strToU8(xml),
    })
    return data
  })
