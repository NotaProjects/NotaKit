import { computed, ref, watch, type Ref } from 'vue'
import type { Editor } from '../../core/edit'
import { steps, type Step, type Pitch } from '../../core/score'
import { pitch_keyboard } from '@engine/nota_wasm'
import { inputContext } from '../../notation/context'

// 实体键和软键盘共用每个编辑器自己的音区、调号与预选变音。
// 数字按 Dolce 的简谱数字读，关系小调仍用 6 作主音。
export function createPitchKeys(editor: Ref<Editor>, numeric: Ref<boolean>, enabled: Ref<boolean>) {
  const shift = ref(0)
  const alter = ref<number | null>(null)
  const current = computed(() => inputContext(editor.value))
  watch(
    [() => current.value.top, () => current.value.fifths, enabled],
    () => {
      shift.value = 0
      alter.value = null
    },
    { flush: 'sync' }
  )
  function keyboard(numbered: boolean): { first: number; shift: number; pitches: Pitch[] } {
    const { key, top } = current.value
    return JSON.parse(pitch_keyboard(key, top, numbered, shift.value))
  }
  const letters = computed(() => keyboard(false))
  const degrees = computed(() => keyboard(true))
  const group = (numbered: boolean) => numbered ? degrees.value : letters.value
  function pitchAt(i: number, numbered: boolean) {
    const pitch = { ...group(numbered).pitches[i] }
    if (alter.value !== null) {
      pitch.alter = alter.value
      if (!alter.value) pitch.natural = true
    }
    return pitch
  }
  const first = computed(() => group(numeric.value).first)
  watch(numeric, numbered => {
    shift.value = group(numbered).shift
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
