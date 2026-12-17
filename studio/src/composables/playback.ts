import { computed, onScopeDispose, reactive, ref, shallowRef } from 'vue'
import { createPlayer, type VoiceMix } from '@notakit/audio'
import type { NotaEditorInstance } from '@notakit/vue'

export function usePlayback(editor: NotaEditorInstance, notify: (message: string) => void) {
  const fail = (e: unknown) => notify(e instanceof Error ? e.message : String(e))
  const player = createPlayer({ onError: fail })
  const preview = ref(false)
  const preparing = ref(false)
  const chord = ref(false)
  const follow = ref(true)
  const metronome = ref(false)
  const volume = ref(0.8)
  const mix = reactive(new Map<number, VoiceMix>())
  const state = shallowRef(player.state)
  const running = computed(() => ['playing','loading'].includes(state.value.status))
  const cursor = computed(() => state.value.cursor)
  const off = player.subscribe(next => { state.value = next })
  let generation = 0
  function reset() {
    mix.clear()
    player.bindEditor(editor, { enabled: preview.value, chord: chord.value })
  }
  reset()
  onScopeDispose(() => { generation++; off(); player.dispose() })

  function toggle(fromSelection = false) {
    if (running.value && !fromSelection) player.pause()
    else void (fromSelection ? player.playSelection() : player.play()).catch(fail)
    editor.focus()
  }
  function togglePreview() {
    const id = ++generation
    preview.value = !preview.value
    player.setPreview({ enabled: preview.value })
    preparing.value = preview.value
    editor.focus()
    if (!preview.value) return
    void player.prepare().catch(e => {
      if (id !== generation) return
      preview.value = false
      player.setPreview({ enabled: false })
      fail(e)
    }).finally(() => { if (id === generation) preparing.value = false })
  }
  function toggleChord() {
    chord.value = !chord.value
    player.setPreview({ chord: chord.value })
  }
  function setVoice(voice: number, field: 'mute' | 'solo') {
    const current = mix.get(voice)
    const next = { ...current, [field]: !current?.[field] }
    player.setVoice(voice, next)
    mix.set(voice, next)
  }
  // 以选区覆盖的小节为范围。反复和跳转均按引擎返回的实际演奏顺序。
  function loop() {
    if (state.value.loop) return player.setLoop(null)
    const { firstSelectedBar, lastSelectedBar, position } = editor.state
    if (!position) throw Error('请先选中要循环的小节')
    const first = firstSelectedBar ?? position.bar
    const last = lastSelectedBar ?? position.bar
    const bars = player.timeline.bars
    const start = bars.find(b => b.bar === first + 1)
    const end = start && bars.find(b => b.bar === last + 1 && b.start >= start.start)
    if (!start || !end) throw Error('演奏顺序中没有这一段')
    player.setLoop({ from: start.start, to: end.end })
  }
  function clickTrack() {
    metronome.value = !metronome.value
    player.setMetronome(metronome.value)
  }
  return { state, cursor, preview, preparing, chord, follow, metronome, volume, mix, running, player,
    toggle, togglePreview, toggleChord, setVoice, loop, clickTrack, reset }
}
