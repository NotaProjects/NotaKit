// SPDX-License-Identifier: GPL-3.0-or-later
import createPolyphone from './engine.mjs'

// WORKERFS 直接读取用户授权的 Blob。所有文件共用 4 MiB 缓存，块号按文件隔离。
function mount(m, files) {
  const blocks = new Map(), ids = new Map(files.map(({ data }, i) => [data, i]))
  const size = 65536
  m.WORKERFS.stream_ops.read = (stream, dst, offset, len, pos) => {
    const file = stream.node.contents
    let n = 0
    while (n < len && pos < file.size) {
      const base = Math.floor(pos / size) * size
      const key = ids.get(file) + '/' + base
      let block = blocks.get(key)
      if (block) blocks.delete(key)
      else {
        if (blocks.size >= 64) blocks.delete(blocks.keys().next().value)
        block = new Uint8Array(m.WORKERFS.reader.readAsArrayBuffer(file.slice(base, base + size)))
      }
      blocks.set(key, block)
      const take = Math.min(len - n, block.length - (pos - base))
      if (take <= 0) throw Error('音源文件读取不完整')
      dst.set(block.subarray(pos - base, pos - base + take), offset + n)
      n += take
      pos += take
    }
    return n
  }
  m.FS.mkdir('/bank')
  m.FS.mount(m.WORKERFS, { blobs: files.map(f => ({ name: f.path, data: f.data })) }, '/bank')
}

let m
async function open(entry, files) {
  m = await createPolyphone()
  if (!m._pp_init(44100)) throw Error('无法初始化 Polyphone')
  m._pp_set_real_time(0)
  mount(m, files)
  const error = m.ccall('openBank', 'string', ['string'], ['/bank/' + entry])
  if (error) throw Error(error)
  const count = m._count()
  if (!count) throw Error('音源中没有可用预设，请检查采样文件')
  return Array.from({ length: count }, (_, i) => {
    const code = m._program(i)
    return { name: m.ccall('label', 'string', ['number'], [i]) || 'Preset ' + (i + 1),
      bank: Math.floor(code / 128), program: code % 128 }
  })
}

function render(index, key, velocity) {
  const zones = m._prepareKey(index, key)
  if (zones < 0) throw Error('采样解码失败，请检查音源与关联文件')
  if (!zones) throw Error('预设未映射 MIDI 音高 ' + key)
  m._startKey(index, key, velocity)
  const frames = 44100 * 3
  const left = new Float32Array(frames), right = new Float32Array(frames)
  let pos = 0
  while (pos < frames) {
    const n = m._pp_render(Math.min(frames - pos, 1024))
    if (n <= 0) throw Error('音源渲染失败')
    const l = m._pp_get_left() / 4, r = m._pp_get_right() / 4
    left.set(m.HEAPF32.subarray(l, l + n), pos)
    right.set(m.HEAPF32.subarray(r, r + n), pos)
    pos += n
    if (!m._pp_get_voice_count()) break
  }
  if (!left.some(Boolean) && !right.some(Boolean)) throw Error('该音符没有可用采样，请检查音域或关联文件')
  return { left, right, frames: pos, sustain: !!m._pp_get_voice_count() }
}

self.onmessage = async ({ data }) => {
  const { id, entry, files, index, key, velocity } = data
  try {
    if (files) self.postMessage({ id, value: await open(entry, files) })
    else {
      const value = render(index, key, velocity)
      self.postMessage({ id, value }, [value.left.buffer, value.right.buffer])
    }
  } catch (e) {
    self.postMessage({ id, error: String(e) })
  }
}
