import { computed, ref, watch, type Ref } from 'vue'
import type { Editor } from '../../core/edit'
import { steps, type Step } from '../../core/score'
import { numbered_pitch } from '@engine/nota_wasm'
import { staffStep, inKey } from '../../core/pitch'
import { contextAt } from '../../notation/context'


// 实体键和软键盘共用每个编辑器自己的音区、调号与预选变音。
// 数字按 Dolce 的简谱数字读，关系小调仍用 6 作主音。
export function createPitchKeys(editor: Ref<Editor>, numeric: Ref<boolean>, enabled: Ref<boolean>) {
  const shift = ref(0)
  const alter = ref<number | null>(null)
  const current = computed(() => contextAt(editor.value.score, editor.value.cursor - 1, editor.value.note ? undefined : editor.value.state.measure, editor.value.state.voice))
  watch(
    [() => current.value.top, () => current.value.fifths, enabled],
    () => {
      shift.value = 0
      alter.value = null
    },
    { flush: 'sync' }
  )
  const octave = computed(() => (current.value.top >= 32 ? 4 : 3) + shift.value)
  function baseStep(numbered: boolean) {
    if (!numbered) return octave.value * 7
    const tl = editor.value.score.timeline
    const key = tl.bars[current.value.bar]?.key ?? tl.header.key ?? 'C'
    return staffStep(JSON.parse(numbered_pitch(key, 1, 0))) + (octave.value - 4) * 7
  }
  function start(numbered: boolean) {
    // 在音域边界整组移动，避免把其他调的 1 截成 C。
    const base = baseStep(numbered)
    return base < 0 ? base + 7 : base > 56 ? base - 7 : base
  }
  function pitchAt(i: number, numbered: boolean) {
    const pitch = inKey(start(numbered) + i, current.value.fifths)
    if (alter.value !== null) {
      pitch.alter = alter.value
      if (!alter.value) pitch.natural = true
    }
    return pitch
  }
  const first = computed(() => start(numeric.value))
  watch(numeric, numbered => {
    shift.value += (first.value - baseStep(numbered)) / 7
  })
  const keys = computed(() =>
    steps.map((_, i) => {
      const pitch = pitchAt(i, numeric.value)
      const symbol =
        alter.value === null ? (numeric.value ? '' : ['♭', '', '♯'][pitch.alter + 1]) : ['♭', '♮', '♯'][alter.value + 1]
      const main = numeric.value ? String(i + 1) : pitch.step
      return { pitch, symbol, main, label: symbol + main + (numeric.value ? '' : pitch.octave) }
    })
  )
  function fromKey(key: string) {
    if (!enabled.value) return
    if (/^[1-7]$/.test(key)) return pitchAt(Number(key) - 1, true)
    const index = steps.indexOf(key.toUpperCase() as Step)
    if (index >= 0) return pitchAt(index, false)
  }
  return { first, keys, shift, alter, fromKey }
}
