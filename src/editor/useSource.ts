import { computed, getCurrentScope, onScopeDispose, ref, shallowReactive, shallowRef, watch } from 'vue'
import { Editor } from '../core/edit'
import { SourceError, type Display } from '../notation'
import type { View } from '../engine/layout'
import { encodeInput, type EncodedInput, type NotaScore } from '../engine/input'
import type { SourceModel } from './view/viewHost'

export type EditorMode = Display | 'symbols'

export function useSource(
  props: { source?: string; mode?: EditorMode; continuousEntry?: boolean | 'overwrite' },
  publish: ((value: string) => void) | undefined,
  invalid: (e: SourceError) => void,
  modeChanged: (mode: EditorMode) => void
) {
  const scope = getCurrentScope()!
  const models = new Map<SourceModel, EncodedInput>()
  const textOnly = () => props.source !== undefined || [...models.values()].some(input => !input.json)
  const create = (source: string) => shallowReactive(new Editor(source, textOnly(), props.continuousEntry))
  const editor = shallowRef(create('[nota]'))
  // 音乐与独立符号是两种互斥的文档，标签切换时各自保留选区和撤销栈。
  let inactive: Editor | undefined
  function forgetInactive() {
    inactive?.dispose()
    inactive = undefined
  }
  onScopeDispose(() => {
    models.clear()
    editor.value.dispose()
    forgetInactive()
  })
  const mode = computed<EditorMode>(() =>
    editor.value.symbols ? 'symbols' : (editor.value.score.notation.header.view ?? 'staff')
  )
  const view = computed<View>(() => mode.value === 'symbols' ? 'staff' : mode.value === 'jianpu' ? 'original' : mode.value)
  const numeric = ref(false)
  watch(view, v => (numeric.value = v === 'original'), { flush: 'sync' })
  const error = ref('')
  let last: string | undefined
  let applying = false
  let invalidModel: SourceModel | undefined

  // 只要有谱码绑定，就在提交前校验改动能否完整写回 NotaScript。
  const requiresText = ref(textOnly())
  function syncStorage() {
    const text = textOnly()
    requiresText.value = text
    editor.value.session.set_text_only(text)
    inactive?.session.set_text_only(text)
  }

  // 父组件回传相同内容时跳过加载，保留选区和撤销历史。外部载入不触发反向写回。
  function bindSource(model: SourceModel) {
    if (!scope.active) throw Error('编辑器已释放')
    const stop = scope.run(() => watch(() => {
      try {
        const input = model.read()
        return input === undefined ? undefined : encodeInput(input)
      } catch (e) {
        return e instanceof Error ? e : Error(String(e))
      }
    }, input => {
      if (!input) return
      const previous = models.get(model)
      try {
        if (input instanceof Error) throw input
        if (!error.value && previous?.json === input.json && previous.data === input.data) return
        applying = true
        models.set(model, input)
        if (previous?.json !== input.json) syncStorage()
        if (editor.value.receive(input.data, input.json)) {
          forgetInactive()
          numeric.value = view.value === 'original'
        }
        if (input.json) input.data = JSON.stringify(editor.value.score.snapshot.score)
        last = input.json ? undefined : input.data
        error.value = ''
        invalidModel = undefined
      } catch (e) {
        invalidModel = model
        error.value = e instanceof Error ? e.message : String(e)
        if (e instanceof SourceError) model.invalid(e)
      } finally {
        applying = false
      }
    }, { immediate: true }))!
    return () => {
      stop()
      if (models.delete(model)) syncStorage()
      if (invalidModel === model) {
        invalidModel = undefined
        error.value = ''
      }
    }
  }

  function load(source: string) {
    const recovering = !!error.value
    if (editor.value.receive(source)) forgetInactive()
    error.value = ''
    numeric.value = view.value === 'original'
    if ((recovering || last !== source) && !applying) {
      last = source
      publish?.(source)
    }
  }
  watch(
    () => props.source,
    (source) => {
      if (source === undefined || (source === last && !error.value)) return
      try {
        applying = true
        load(source)
        last = source
      } catch (e) {
        if (!(e instanceof SourceError)) throw e
        last = undefined
        error.value = e.message
        invalid(e)
      } finally {
        applying = false
      }
    },
    { flush: 'sync', immediate: true }
  )
  watch(
    () => editor.value.score,
    () => {
      if (applying || error.value) return
      const doc = editor.value
      // 结构化模型和无文本订阅的工作台无需在每次改音时同步写出整谱。
      const script = (publish || requiresText.value) && !doc.score.sourceError ? doc.session.source() : undefined
      let score: string | undefined
      for (const [model, input] of models) {
        // 整谱直接取本次提交的快照，保留谱码无法表示的字段，也不把内部对象交给宿主修改。
        const data = input.json ? (score ??= JSON.stringify(doc.score.snapshot.score)) : script
        if (data === undefined || input.data === data) continue
        input.data = data
        model.update(input.json ? JSON.parse(data) : data)
      }
      if (script === undefined || last === script) return
      last = script
      publish?.(script)
    },
    { flush: 'sync' }
  )
  function setMode(next: EditorMode) {
    if (mode.value === next || error.value) return
    const symbols = next === 'symbols'
    const switching = symbols !== editor.value.symbols
    const target = switching ? inactive ?? create('') : editor.value
    if (next !== 'symbols') target.display(next === 'jianpu' ? 'original' : next)
    else if (!target.symbols) target.state = { ...target.state, symbolCursor: 0 }
    if (switching) {
      inactive = editor.value
      editor.value = target
    }
  }
  if (props.mode && !props.source?.trim()) setMode(props.mode)
  watch(() => props.mode, next => { if (next) setMode(next) })
  watch(mode, value => modeChanged(value), { immediate: true })
  return { editor, requiresText, mode, view, numeric, error, load, setMode, forgetInactive, bindSource,
    getScore: (): NotaScore => JSON.parse(editor.value.session.score()) }
}
