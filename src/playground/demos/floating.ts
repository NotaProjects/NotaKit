import { useTemplateRef } from 'vue'
import { useFloatingPanel } from '../../editor/controls/host/floating'

export function useFloatingToolbar() {
  return useFloatingPanel(useTemplateRef<HTMLElement>('panel'), useTemplateRef<HTMLElement>('home'))
}
