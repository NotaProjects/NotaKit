import { defaultTheme, isHexColor } from './theme'
import { computed, onUnmounted, ref, watch } from 'vue'
import type { PanelLayout } from '@notakit/vue'

const preferences = 'notakit.playground.preferences'

export function downloadFile(filename: string, content: string, type: string) {
  const link = document.createElement('a')
  link.href = URL.createObjectURL(new Blob([content], { type: type + ';charset=utf-8' }))
  link.download = filename
  link.click()
  setTimeout(() => URL.revokeObjectURL(link.href), 1000)
}

export function usePreferences(hasOpenPanels: () => boolean) {
  const theme = ref(defaultTheme)
  const panelMode = ref<'auto' | 'inline' | 'floating'>('auto')
  const panelLayout = ref<PanelLayout>({})
  const media = matchMedia('(min-width: 760px)')
  const wide = ref(media.matches)
  // 自动切换输入组件会卸载其面板。等最后一个面板关闭再应用当前宽度的偏好。
  const resize = () => { if (!hasOpenPanels()) wide.value = media.matches }
  watch(hasOpenPanels, resize)
  media.addEventListener('change', resize)
  onUnmounted(() => media.removeEventListener('change', resize))

  // 只记住手动偏离默认值的选择，调整窗口不会把另一种宽度的偏好覆盖掉。
  const wideKeyboard = ref(false)
  const narrowToolbar = ref(false)
  const inputMode = computed<'keyboard' | 'compact'>({
    get: () => (wide.value ? wideKeyboard.value : !narrowToolbar.value) ? 'keyboard' : 'compact',
    set(mode) {
      if (wide.value) wideKeyboard.value = mode === 'keyboard'
      else narrowToolbar.value = mode === 'compact'
    },
  })
  try {
    const saved = JSON.parse(localStorage.getItem(preferences) ?? '{}')
    if (isHexColor(saved.theme)) theme.value = saved.theme
    if (saved.panelMode === 'inline' || saved.panelMode === 'floating') panelMode.value = saved.panelMode
    const { position, marksSize } = saved.panelLayout ?? {}
    if (Number.isFinite(position?.x) && Number.isFinite(position?.y)) panelLayout.value.position = position
    if (Number.isFinite(marksSize?.width) && marksSize.width > 0 && Number.isFinite(marksSize.height) && marksSize.height > 0) {
      panelLayout.value.marksSize = marksSize
    }
    wideKeyboard.value = saved.wideKeyboard === true
    narrowToolbar.value = saved.narrowToolbar === true
  } catch { /* 无法读取偏好时用默认值。 */ }
  watch([theme, panelMode, panelLayout, wideKeyboard, narrowToolbar], () => {
    try {
      localStorage.setItem(preferences, JSON.stringify({
        theme: theme.value, panelMode: panelMode.value, panelLayout: panelLayout.value,
        wideKeyboard: wideKeyboard.value, narrowToolbar: narrowToolbar.value,
      }))
    } catch { /* 偏好仅在本次访问生效。 */ }
  })
  return { theme, panelMode, panelLayout, inputMode }
}
