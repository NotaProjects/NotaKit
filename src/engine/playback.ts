import { native } from '../notation/reader.js'
import { encodeInput, type RenderInput } from './input.js'
import type { PlaybackTimeline } from './performance.js'

export function playbackApi(load: () => Promise<void>, build: (data: string, json: boolean) => string) {
  return async (source: RenderInput): Promise<PlaybackTimeline> => {
    const { data, json } = encodeInput(source)
    await load()
    return JSON.parse(native(() => build(data, json), json ? undefined : data))
  }
}
