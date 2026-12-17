import { playback_timeline } from '@engine/nota_wasm'
import { loadWasm } from './host'
import { playbackApi } from './playback'

export const buildPlaybackTimeline = playbackApi(loadWasm, playback_timeline)
