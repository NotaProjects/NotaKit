import { useTemplateRef } from 'vue'
import { useFloatingPanel } from '@notakit/vue'

export function useFloatingToolbar() {
  return useFloatingPanel(useTemplateRef<HTMLElement>('panel'), useTemplateRef<HTMLElement>('home'))
}
