import { reactive, ref, shallowRef } from 'vue'
import { matchPreset } from '@notakit/audio'
import type { Instrument, NotaPlayer, Preset } from '@notakit/audio'
import { createLibrary, type Resource } from '@notakit/audio-resources'

export function useSounds(player: NotaPlayer) {
  const library = createLibrary(async () => (await import('@notakit/polyphone')).polyphone)
  const resources = shallowRef<Resource[]>([])
  const beatSound = ref<'woodblock' | 'clap'>('woodblock')
  const keys = reactive({ strong: 76, weak: 77 })
  const choices = reactive(new Map<number, { id: string; preset: Preset }>())

  const tracks = new Map<number, string | undefined>()
  const manual = reactive(new Set<number>())
  const storageKey = 'notakit.instrumentDefaults'
  type Choice = { id: string; preset: Preset }
  const defaults = reactive(new Map<string, Choice>())
  try {
    for (const [key, choice] of JSON.parse(localStorage.getItem(storageKey) || '[]')) {
      if (typeof key === 'string' && choice?.id && choice.preset) defaults.set(key, choice)
    }
  } catch { /* 无本机偏好时自动匹配 */ }
  let gm: Resource[] = []
  let reading = 0
  let requested = false
  async function refresh() {
    requested = true
    const token = ++reading
    const list = await library.list()
    if (token !== reading) return
    resources.value = list
    gm = list.filter(r => {
      if (/\.sfz$/i.test(r.entry) || r.presets.length < 128) return false
      const programs = new Set(r.presets.filter(p => p.bank === 0 && p.program >= 0 && p.program < 128).map(p => p.program))
      return programs.size === 128
    })
    for (const voice of tracks.keys()) if (!manual.has(voice)) automatic(voice)
  }
  function automatic(voice: number) {
    manual.delete(voice)
    const id = tracks.get(voice)
    const preferred = id && defaults.get(id)
    if (preferred) {
      const resource = resources.value.find(r => r.id === preferred.id)
      const preset = resource?.presets.find(p => p.bank === preferred.preset.bank && p.program === preferred.preset.program)
      if (preset) return route(voice, resource, preset)
    }
    if (id) {
      for (const resource of gm) {
        const preset = matchPreset(id, resource.presets)
        if (preset) return route(voice, resource, preset)
      }
    }
    route(voice)
  }
  function remember(id: string, choice?: Choice) {
    if (choice) defaults.set(id, choice)
    else defaults.delete(id)
    try { localStorage.setItem(storageKey, JSON.stringify([...defaults])) } catch { /* 当前会话仍可用 */ }
    for (const [voice, instrument] of tracks) if (instrument === id && !manual.has(voice)) automatic(voice)
  }
  function sync(rows: { voice: number; instrument?: string }[]) {
    const ids = new Set(rows.map(r => r.voice))
    for (const voice of tracks.keys()) if (!ids.has(voice)) {
      tracks.delete(voice)
      manual.delete(voice)
      route(voice)
    }
    for (const { voice, instrument } of rows) {
      if (tracks.has(voice) && tracks.get(voice) === instrument) continue
      tracks.set(voice, instrument)
      automatic(voice)
    }
    if (!requested && rows.some(r => r.instrument)) void refresh().catch(() => { requested = false })
  }
  function assign(voice: number, resource?: Resource, preset?: Preset, builtin?: 'clap' | 'woodblock') {
    if (voice) manual.add(voice)
    route(voice, resource, preset, builtin)
  }
  function route(voice: number, resource?: Resource, preset = resource?.presets[0], builtin: 'clap' | 'woodblock' = 'woodblock') {
    const old = choices.get(voice)
    if (voice && old?.id === resource?.id && old?.preset.bank === preset?.bank && old?.preset.program === preset?.program) return
    if (resource && preset) {
      const { id } = resource
      // 选音色只保存引用，用户按播放或试听时才打开文件。
      let ready: Instrument | undefined
      const route: Instrument = {
        get shaped() { return ready?.shaped },
        async prepare(ctx, tones) {
          const bank = await library.open(id)
          ready = bank.instrument(preset)
          await ready.prepare(ctx, tones)
        },
        create(ctx, sound) {
          if (!ready) throw Error('音色尚未加载')
          return ready.create(ctx, sound)
        },
      }
      if (voice === 0) player.setMetronomeSound({ instrument: route, ...keys })
      else player.setInstrument(voice, route)
      choices.set(voice, { id, preset })
    } else {
      if (voice === 0) {
        beatSound.value = builtin
        player.setMetronomeSound(builtin)
      } else player.setInstrument(voice)
      choices.delete(voice)
    }
    if (old && !Array.from(choices.values()).some(c => c.id === old.id)) library.release(old.id)
  }
  function setKey(which: 'strong' | 'weak', key: number) {
    const choice = choices.get(0)
    if (!choice) return
    keys[which] = Math.max(0, Math.min(127, Math.round(key)))
    assign(0, resources.value.find(r => r.id === choice.id), choice.preset)
  }
  async function remove(id: string) {
    await library.remove(id)
    gm = gm.filter(r => r.id !== id)
    resources.value = resources.value.filter(r => r.id !== id)
    for (const [voice, choice] of choices) if (choice.id === id) {
      manual.delete(voice)
      route(voice)
    }
    for (const [key, choice] of defaults) if (choice.id === id) remember(key)
    await refresh()
  }
  function reset() {
    tracks.clear()
    manual.clear()
    library.dispose()
    choices.clear()
    beatSound.value = 'woodblock'
    keys.strong = 76
    keys.weak = 77
    player.setMetronomeSound('woodblock')
  }
  return { sync, automatic, manual, defaults, remember, library, keys, setKey, beatSound, choices, resources, assign, remove, refresh, reset }
}
