import { computed, ref } from 'vue'
import { markGroups, type KeyboardTool } from './toolPage'

const defaults: KeyboardTool[] = ['dynamic', 'playing', 'repeats']
const categories = new Map(Object.entries(markGroups).map(([key, label]) => [label as string, key as KeyboardTool]))

// 仅在命令生效后记录。谱面和独立符号的快捷位分别维护，固定项不参与轮换。
export function createKeyboardTools(symbols: () => boolean, fixed: () => readonly KeyboardTool[] | undefined) {
  const music = ref<KeyboardTool[]>([])
  const standalone = ref<KeyboardTool[]>([])
  const history = () => symbols() ? standalone : music
  const supported = (t: KeyboardTool) => !!t && (!symbols() || defaults.includes(t) || t === 'tempo')
  const pinned = computed(() => [...new Set(fixed())].filter(supported).slice(0, 3))
  function remember(tool: KeyboardTool | undefined) {
    if (!tool || !supported(tool) || pinned.value.includes(tool)) return
    const recent = history()
    recent.value = [tool, ...recent.value.filter(t => t !== tool)]
  }
  const keys = computed(() => {
    const recent = [...new Set([...history().value, ...defaults])].filter(t => !pinned.value.includes(t))
    return [...recent.slice(0, 3 - pinned.value.length), ...pinned.value]
  })
  return { keys, remember, category: (label: string) => remember(categories.get(label)) }
}
