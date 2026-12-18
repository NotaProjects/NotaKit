import type { Mp3Encoder } from '@breezystack/lamejs'

import blockLicense from '../../../licenses/MS-Basic.txt?raw'

export type AudioFormat = 'mp3' | 'wav'

// 将采样署名随录音保留。MP3 使用 ID3v2.3 TCOP，WAV 在 PCM 之后追加 LIST/INFO。
function sampleNotice(format: AudioFormat) {
  const text = new TextEncoder().encode('MS Basic - High Woodblock & Low Woodblock\n' + blockLicense)
  const mp3 = format === 'mp3'
  const tag = new Uint8Array(21 + text.length + (!mp3 && text.length % 2 === 0 ? 1 : 0))
  const view = new DataView(tag.buffer)
  if (mp3) {
    tag.set([73, 68, 51, 3])
    // ID3 标签大小每字节只使用低 7 位，帧大小按大端整数写入。
    for (let i = 0; i < 4; i++) tag[9 - i] = ((tag.length - 10) >>> (7 * i)) & 127
    tag.set(new TextEncoder().encode('TCOP'), 10)
    view.setUint32(14, text.length + 1)
    tag.set(text, 21)
  } else {
    tag.set(new TextEncoder().encode('LIST'))
    view.setUint32(4, tag.length - 8, true)
    tag.set(new TextEncoder().encode('INFOICOP'), 8)
    view.setUint32(16, text.length + 1, true)
    tag.set(text, 20)
  }
  return tag
}

function wavHeader(frames: number, rate: number, extra: number) {
  const bytes = new ArrayBuffer(44)
  const header = new DataView(bytes)
  function text(offset: number, value: string) {
    new Uint8Array(bytes, offset, value.length).set(new TextEncoder().encode(value))
  }
  text(0, 'RIFF')
  header.setUint32(4, 36 + frames * 4 + extra, true)
  text(8, 'WAVEfmt ')
  header.setUint32(16, 16, true)
  header.setUint16(20, 1, true)
  header.setUint16(22, 2, true)
  header.setUint32(24, rate, true)
  header.setUint32(28, rate * 4, true)
  header.setUint16(32, 4, true)
  header.setUint16(34, 16, true)
  text(36, 'data')
  header.setUint32(40, frames * 4, true)
  return bytes
}

function pcm(sample: number) {
  return Math.round(Math.max(-1, Math.min(1, sample)) * (sample < 0 ? 32768 : 32767))
}

// 两个格式都保留播放器的增益，不单独归一化各声部。
export async function encodeAudio(audio: AudioBuffer, format: AudioFormat, signal: AbortSignal, withClicks: boolean) {
  const notice = withClicks ? sampleNotice(format) : undefined
  const parts: BlobPart[] = []
  let encoder: Mp3Encoder | undefined
  if (format === 'mp3') {
    if (notice) parts.push(notice)
    const { Mp3Encoder } = await import('@breezystack/lamejs')
    encoder = new Mp3Encoder(2, audio.sampleRate, 192)
  } else parts.push(wavHeader(audio.length, audio.sampleRate, notice?.length ?? 0))
  const left = audio.getChannelData(0), right = audio.getChannelData(1)
  const block = encoder ? 1152 : 32768
  let yielded = performance.now()
  for (let i = 0; i < audio.length; i += block) {
    signal.throwIfAborted()
    const size = Math.min(block, audio.length - i)
    if (encoder) {
      const l = Int16Array.from(left.subarray(i, i + size), pcm)
      const r = Int16Array.from(right.subarray(i, i + size), pcm)
      parts.push(new Uint8Array(encoder.encodeBuffer(l, r)))
    } else {
      const samples = new DataView(new ArrayBuffer(size * 4))
      for (let j = 0; j < size; j++) {
        samples.setInt16(j * 4, pcm(left[i + j]), true)
        samples.setInt16(j * 4 + 2, pcm(right[i + j]), true)
      }
      parts.push(samples.buffer)
    }
    if (performance.now() - yielded > 16) {
      await new Promise(resolve => setTimeout(resolve, 0))
      yielded = performance.now()
    }
  }
  if (encoder) parts.push(new Uint8Array(encoder.flush()))
  else if (notice) parts.push(notice)
  return new Blob(parts, { type: encoder ? 'audio/mpeg' : 'audio/wav' })
}

export const picker = window as Window & {
  showDirectoryPicker?: (options: { mode: 'readwrite'; id: string }) => Promise<FileSystemDirectoryHandle>
}

export function fileStem(text: string) {
  return Array.from(text.replace(/[\\/:*?"<>|\x00-\x1f]/g, '_').trim()).slice(0, 32).join('') || '乐谱'
}

// 不覆盖上次导出的录音，也不把同名目录当作文件。
export async function writeTrack(folder: FileSystemDirectoryHandle, stem: string, format: AudioFormat, audio: Blob, signal: AbortSignal) {
  for (let index = 1; ; index++) {
    signal.throwIfAborted()
    const name = stem + (index === 1 ? '' : ' (' + index + ')') + '.' + format
    try {
      await folder.getFileHandle(name)
      continue
    } catch (e) {
      if (!(e instanceof DOMException)) throw e
      if (e.name === 'TypeMismatchError') continue
      if (e.name !== 'NotFoundError') throw e
    }
    signal.throwIfAborted()
    const handle = await folder.getFileHandle(name, { create: true })
    const stream = await handle.createWritable()
    try {
      await stream.write(audio)
      signal.throwIfAborted()
      await stream.close()
    } catch (error) {
      await stream.abort().catch(() => {})
      throw error
    }
    return
  }
}
