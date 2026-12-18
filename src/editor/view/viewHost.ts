import type { ToolRequest } from '../controls/panels'
import type { PageArrangement } from './pageArrangement'
import type { LayoutOptions, RenderInput, RenderOptions } from '../../engine/input'
import type { SourceError } from '../../notation/reader'
import type { LayoutResult } from '../../engine/layout'
import type { Display } from '../../notation/types'

// 仅在可编辑视图挂载时交给交互层。屏幕可以替换 SVG，指针捕获始终留在宿主上。
export interface ViewHost {
  readonly area: HTMLElement
  readonly screen: HTMLElement
  readonly layoutOptions?: LayoutOptions
  readonly mode?: Display
  readonly width?: number
  readonly zoom?: number
  readonly showBreaks?: boolean
  readonly pageArrangement?: PageArrangement
  readonly requestTool?: (request: ToolRequest) => void
  editLyrics?: (verse?: number) => void
  focus(): void
  present(fragment: LayoutResult, preview?: boolean, output?: LayoutResult): SVGSVGElement
  clear(error?: string, retry?: () => void): void
}

export const viewBindings = new WeakMap<ViewEditor, () => ViewBinding | undefined>()
// 展示入口只认识这套约定，不持有编辑器、撤销历史或临时手势。
export interface ViewEditor {
  setZoom(percent: number): void
  readonly layoutOptions?: LayoutOptions
  readonly failed: boolean
  readonly error: string
  retry(): Promise<void>
}

export interface SourceModel {
  read(): RenderInput | undefined
  update(value: RenderInput): void
  invalid(error: SourceError): void
}

export interface ViewBinding {
  bindSource(model: SourceModel): () => void
  readonly revision: object
  readonly width: number
  render(options: RenderOptions, positions?: boolean): LayoutResult | undefined
  attach(host: ViewHost): () => void
}
