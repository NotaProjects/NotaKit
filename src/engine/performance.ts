/** time/start/end/duration 是原速下的秒数，beat/endBeat 是四分音符数。 */
export interface PlaybackTimeline {
  duration: number
  beats: number
  voices: { id: number; part: number; name: string; instrument?: string }[]
  bars: PlaybackBar[]
  tempos: { beat: number; time: number; bpm: number }[]
  clicks: { time: number; down: boolean }[]
  notes: PlaybackNote[]
  anchors: PlaybackPosition[]
  warnings: string[]
}

export interface PlaybackBar {
  /** bar 与 occurrence 从 1 开始，measure 是谱内 ID。 */
  bar: number
  measure: number
  occurrence: number
  start: number
  end: number
  beat: number
  meter: [number, number] | null
  /** 完整小节内各拍组的长度，单位为四分音符。 */
  pulses: number[]
  fifths: number
  minor: boolean
}

export interface PlaybackTone {
  note: number | null
  pitch: number
  percussion: boolean
}

export interface PlaybackNote extends PlaybackTone {
  event: number
  voice: number
  velocity: number
  start: number
  end: number
  beat: number
  endBeat: number
}

export interface PlaybackPosition {
  bar: number
  measure: number
  occurrence: number
  time: number
  beat: number
  events: number[]
}

export type PlaybackTarget = { event: number; occurrence?: number } | { bar: number; occurrence?: number }
export type EditorPlaybackEvent =
  | { type: 'change' | 'dispose' }
  | { type: 'preview'; event: number; voice?: number; tones: PlaybackTone[]; note?: number }

/** 编辑器实现此接口。音频模块不依赖 Vue 或另一份 WASM。 */
export interface PlaybackSession {
  getPlaybackTimeline(): PlaybackTimeline
  getPlaybackTarget(): PlaybackTarget | undefined
  onPlayback(listener: (event: EditorPlaybackEvent) => void): () => void
}
