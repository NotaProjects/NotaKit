import { instruments } from '../engine/instruments.js'
import type { Instrument } from './piano.js'

export interface BankFile { path: string; data: Blob }
export interface Preset { bank: number; program: number; name: string }
export interface SoundBank {
  readonly presets: readonly Preset[]
  instrument(preset: Preset): Instrument
  dispose(): void
}

/** 由宿主注入。音频包不加载任何外部合成器或存储服务。 */
export interface SoundEngine {
  open(entry: string, files: readonly BankFile[]): Promise<SoundBank>
}

/** 由宿主选择 GM 音源，按零起始的 program 查找。 */
export function matchPreset(id: string, presets: readonly Preset[]) {
  const item = instruments.find(i => i.id === id)
  if (!item) return
  return presets.find(p => p.bank === 0 && p.program === item.program)
}
