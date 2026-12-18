import { nextTick, onScopeDispose, shallowRef, watch } from 'vue'
import { remove, update } from '../../core/commands'
import type { Editor } from '../../core/edit'
import type { InteractionContext } from '../useNotaEditor'
import type { ViewHost } from '../view/viewHost'
import { noteAt, type Target } from './geometry'

// 汉字逐音分配，标点附在前字上，外文按空白分词。
function splitLyrics(text: string) {
  const words: string[] = []
  for (const part of text.match(/\p{Script=Han}|[\p{P}\p{S}]+|[^\p{Script=Han}\p{P}\p{S}\s]+/gu) ?? []) {
    if (words.length && /^[\p{P}\p{S}]/u.test(part)) words[words.length - 1] += part
    else words.push(part)
  }
  return words
}

export function inlineLyrics(host: ViewHost, editor: Editor, ctx: InteractionContext,
  targets: () => Target[], signal: AbortSignal) {
  const { area } = host
  const current = shallowRef<{ id: number; verse: number }>()
  const input = document.createElement('input')
  input.className = 'nk-inline-lyric'
  input.autocomplete = 'off'
  input.spellcheck = false
  const line = () => ctx.api.state.lyrics
  // 已经在面板指定延音的字占用整个范围，续填从范围后的音开始。
  function writable(verse: number) {
    const spans = new Map<number, number>()
    for (const { kind: { Lyric: lyric } } of editor.score.snapshot.score.body.Music!.marks) {
      if (lyric?.verse === verse && lyric.end) spans.set(lyric.start, lyric.end)
    }
    const items = line()
    const positions = new Map(items.map((item, i) => [item.note.id, i]))
    let until = -1
    return items.filter(({ note }, i) => {
      const covered = i <= until
      const end = spans.get(note.id)
      if (end) until = Math.max(until, positions.get(end) ?? i)
      return !covered || !!note.lyrics[verse - 1]
    })
  }
  let composing = false
  let anchor: SVGRectElement | undefined
  function place() {
    if (!anchor?.isConnected || !current.value) return
    const rect = anchor.getBoundingClientRect()
    const canvas = area.getBoundingClientRect()
    const size = Math.max(16, rect.height)
    Object.assign(input.style, {
      left: rect.left + rect.width / 2 - canvas.left + area.scrollLeft - area.clientLeft + 'px',
      top: rect.top + rect.height / 2 - canvas.top + area.scrollTop - area.clientTop + 'px',
      fontSize: size + 'px', width: Math.max(size * 1.45, rect.width + 6) + 'px',
    })
  }
  const resize = new ResizeObserver(place)
  function close() {
    if (!current.value) return
    current.value = undefined
    composing = false
    anchor = undefined
    resize.disconnect()
    input.remove()
  }
  onScopeDispose(close)
  input.onblur = close
  input.onpointerdown = event => event.stopPropagation()
  function go(index: number, verse = 1) {
    const item = writable(verse).find(t => t.index === index)
    if (!item || verse < 1 || verse > 65535 || editor.pending) return
    editor.select(index)
    current.value = { id: item.note.id, verse }
    input.setCustomValidity('')
    input.value = item.note.lyrics[verse - 1] ?? ''
    input.setAttribute('aria-label', '第' + verse + '段')
    if (!input.isConnected) area.append(input)
    input.focus({ preventScroll: true })
    input.select()
  }
  function locate(svg: SVGSVGElement) {
    const here = current.value
    if (!here) return
    anchor = svg.querySelector<SVGRectElement>(`[data-lyric="${here.id}-${here.verse}"]`) ?? undefined
    if (!anchor) return close()
    resize.disconnect()
    resize.observe(area)
    resize.observe(svg)
    nextTick(() => {
      if (current.value !== here) return
      place()
      input.scrollIntoView({ block: 'nearest', inline: 'nearest' })
    })
  }
  // 用排版引擎预演空格所在的歌词行，预演字不会写入乐谱。
  function preview() {
    const here = current.value
    if (!here || editor.note?.id !== here.id || editor.note.lyrics[here.verse - 1]) return
    return update(undefined, { Lyric: { start: here.id, verse: here.verse, text: '字' } })
  }
  watch(() => editor.note?.id, id => {
    if (current.value && current.value.id !== id) close()
  })
  area.addEventListener('pointerdown', event => {
    if (!current.value || event.button || composing) return
    const target = noteAt(targets(), event.target)
    const item = target && line().find(t => t.note.id === target.id || target.shared?.includes(t.note.id))
    if (!item) return
    event.preventDefault()
    event.stopPropagation()
    go(item.index, current.value.verse)
  }, { capture: true, signal })

  function commit() {
    const here = current.value
    if (!here || composing || editor.note?.id !== here.id) return
    const items = writable(here.verse)
    const start = items.findIndex(t => t.note.id === here.id)
    if (start < 0) return
    const { verse } = here
    input.setCustomValidity('')
    const text = input.value
    if (text === (editor.note.lyrics[verse - 1] ?? '')) return
    const words = splitLyrics(text)
    if (!words.length) words.push('')
    if (words.length > items.length - start) {
      input.setCustomValidity('剩余音符不足，请缩短歌词后重新输入')
      input.reportValidity()
      input.select()
      return
    }
    const marks = editor.score.snapshot.score.body.Music!.marks
    const commands = words.flatMap((word, i) => {
      const note = items[start + i].note
      if (word === (note.lyrics[verse - 1] ?? '')) return []
      const old = marks.find(m => m.kind.Lyric?.start === note.id && m.kind.Lyric.verse === verse)
      if (!word) return old ? [remove(old.id)] : []
      return [update(old?.id, { Lyric: { ...old?.kind.Lyric, start: note.id, verse, text: word } })]
    })
    if (commands.length && !editor.apply(commands)) return
    const advance = words.length > 1 || /\p{Script=Han}/u.test(text)
    if (advance) go(items[Math.min(start + words.length, items.length - 1)].index, verse)
  }
  input.addEventListener('compositionstart', () => { composing = true })
  input.addEventListener('compositionend', () => {
    composing = false
    queueMicrotask(commit)
  })
  input.oninput = event => {
    if (!(event as InputEvent).isComposing && !composing) commit()
  }
  input.onkeydown = event => {
    event.stopPropagation()
    if (event.isComposing || composing || event.keyCode === 229 || !current.value) return
    const { key, shiftKey } = event
    const { verse } = current.value
    if (key === 'Escape') host.focus()
    else if (key === 'Tab' || key === ' ') {
      const items = writable(verse)
      const i = items.findIndex(t => t.note.id === current.value?.id)
      const next = items[i + (shiftKey ? -1 : 1)]
      if (next) go(next.index, verse)
    } else if (key === 'Enter' || key === 'ArrowDown' || key === 'ArrowUp') {
      const row = verse + (key === 'ArrowUp' ? -1 : 1)
      if (row <= line().reduce((max, t) => Math.max(max, t.note.lyrics.length), 0) + 1)
        go(editor.state.selected, row)
    } else if ((event.ctrlKey || event.metaKey) && key.toLowerCase() === 'z') {
      close()
      if (shiftKey) ctx.api.redo()
      else ctx.api.undo()
      host.focus()
    } else return
    event.preventDefault()
  }
  function start(verse = 1) {
    if (!Number.isInteger(verse) || verse < 1 || verse > 65535) return
    const item = writable(verse).find(t => t.index >= editor.state.selected)
    if (item) go(item.index, verse)
  }
  host.editLyrics = start
  onScopeDispose(() => { delete host.editLyrics })
  return { current, go, start, preview, locate }
}
