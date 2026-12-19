// SPDX-License-Identifier: GPL-3.0-or-later
import type { Instrument, InstrumentTone, Preset, SoundEngine } from '@notakit/audio'

interface Rendered { left: Float32Array; right: Float32Array; frames: number; sustain: boolean }

function makeSample(ctx: BaseAudioContext, raw: Rendered) {
  const { frames, sustain } = raw
  const buffer = ctx.createBuffer(2, frames, 44100)
  const start = frames - 44100
  for (const [channel, samples] of [raw.left, raw.right].entries()) {
    const data = buffer.getChannelData(channel)
    data.set(samples.subarray(0, frames))
    if (!sustain) continue
    // 长音用最后一秒续响，在循环点前交叉淡化 50 ms。
    for (let i = 1; i <= 2205; i++) {
      const t = i / 2205
      data[frames - i] = data[frames - i] * t + data[start - i] * (1 - t)
    }
  }
  return { buffer, loop: sustain ? start / 44100 : 0 }
}

export const polyphone: SoundEngine = {
  async open(entry, files) {
    if (!files.some(f => f.path === entry) || files.some(f => f.path.split(/[\\/]/).some(p =>
      !p || p === '.' || p === '..' || p === '__proto__' || p === 'constructor' || p.includes('\0'))))
      throw Error('无效的音源路径')
    const worker = new Worker(new URL('./polyphone-worker.js', import.meta.url), { type: 'module', name: 'Polyphone' })
    let next = 0, ended = false
    const pending = new Map<number, { resolve(value: unknown): void; reject(error: Error): void }>()
    // 活跃声部持有强引用。切换预设后，未再使用的 PCM 可以回收。
    const instruments = new Map<number, WeakRef<Instrument>>()
    function dispose(error = new Error('音源已释放')) {
      ended = true
      worker.terminate()
      for (const p of pending.values()) p.reject(error)
      pending.clear()
      for (const ins of instruments.values()) ins.deref()?.dispose?.()
      instruments.clear()
    }
    worker.onerror = event => dispose(new Error(event.message || 'Polyphone 加载失败'))
    worker.onmessage = ({ data: { id, value, error } }) => {
      const p = pending.get(id)
      pending.delete(id)
      if (error) p?.reject(new Error(error))
      else p?.resolve(value)
    }
    function request<T>(params: object) {
      return new Promise<T>((resolve, reject) => {
        if (ended) return reject(Error('音源已释放'))
        const id = ++next
        pending.set(id, { resolve: value => resolve(value as T), reject })
        try { worker.postMessage({ id, ...params }) }
        catch (error) { pending.delete(id); reject(error) }
      })
    }
    try {
      const presets = await request<Preset[]>({ entry, files })
      return {
        presets, dispose,
        instrument(preset) {
          const index = presets.findIndex(p => p.bank === preset.bank && p.program === preset.program)
          if (index < 0 || ended) throw Error('找不到音色，请重新选择')
          const current = instruments.get(index)?.deref()
          if (current) return current
          const samples = new Map<number, ReturnType<typeof makeSample>>()
          const loading = new Map<number, Promise<void>>()
          const idOf = (tone: InstrumentTone) => tone.pitch * 128 + (tone.velocity ?? 92)
          const instrument: Instrument = {
            shaped: true,
            async prepare(ctx, tones) {
              const wanted = new Set(tones.map(idOf))
              for (const id of wanted) {
                if (samples.has(id)) continue
                let job = loading.get(id)
                if (!job) {
                  job = request<Rendered>({ index, key: Math.floor(id / 128), velocity: id % 128 })
                    .then(raw => { samples.set(id, makeSample(ctx, raw)) }).finally(() => loading.delete(id))
                  loading.set(id, job)
                }
                await job
              }
            },
            create(ctx, sound) {
              const sample = samples.get(idOf(sound))
              if (!sample) throw Error('音色尚未准备好')
              const source = ctx.createBufferSource()
              source.buffer = sample.buffer
              if (sample.loop) {
                source.loop = true
                source.loopStart = sample.loop
                source.loopEnd = sample.buffer.duration
              }
              return source
            },
            dispose() {
              samples.clear()
              if (instruments.get(index)?.deref() === instrument) instruments.delete(index)
            },
          }
          instruments.set(index, new WeakRef(instrument))
          return instrument
        },
      }
    } catch (error) { dispose(); throw error }
  },
}
