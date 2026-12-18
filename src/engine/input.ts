import type { Display } from '../notation/types.js'
import { native } from '../notation/reader'

export interface ScoreHeader {
  title?: string | null
  subtitle?: string | null
  lyricist?: string | null
  composer?: string | null
  arranger?: string | null
  credit?: string | null
}

export type FontRole = 'title' | 'subtitle' | 'credit' | 'lyric' | 'note' | 'expression' | 'keyMeter'
export type PrintFont = { family?: string; size?: string; bold?: boolean; italic?: boolean }
export type PrintFonts = Partial<Record<FontRole, PrintFont>>
export type Paper = 'A3' | 'A4' | 'A5' | 'B5' | 'Letter' | { Custom: [string, string] }
export interface PageOptions {
  paper?: Paper
  landscape?: boolean
  /** 顺序为上、右、下、左，单位 mm。 */
  margins?: [string, string, string, string]
}

/** NotaScore 的序列化结构。音乐内部的标识、时值和引用由 Rust 统一校验。 */
export interface NotaScore extends ScoreHeader {
  view: 'Staff' | 'Jianpu' | 'Mixed' | 'Single'
  print: PageOptions & { fonts?: PrintFonts; hide: string[]; width?: string | null; bar_numbers?: 'system' | 'off' | { every: number }; lines?: 'auto' | 'phrase' | { fixed: number }; line_gap?: string | null }
  body: { Music: import('./music.js').Music } | { Symbols: { id: number; args: string[] }[] }
}

export type RenderInput = string | NotaScore
export type Pagination = 'source' | 'continuous'
export interface LayoutOptions {
  /** 设为 false 时隐藏谱头和编辑入口，保留原谱。 */
  showHeader?: boolean
  /** 连续模式忽略纸型，强制换页按换行显示，不修改源谱。 */
  pagination?: Pagination
  /** 宿主指定的实际栏宽（毫米），优先于谱内 width。 */
  columnWidthMm?: number
}

export interface RenderOptions {
  layoutOptions?: LayoutOptions
  /** 单位 pt，默认 480。谱内的印刷宽度优先。 */
  width?: number
  mode?: Display
  /** 默认嵌入用到的随包字体和许可。 */
  embedFonts?: boolean
}

/** WASM 接收字符串和格式标记。只按调用方传入的类型区分谱码和整谱。 */
export interface EncodedInput {
  data: string
  json: boolean
}

export function encodeInput(input: RenderInput): EncodedInput {
  if (typeof input === 'string') return { data: input, json: false }
  const data = JSON.stringify(input)
  if (typeof data !== 'string') throw Error('请提供 NotaScript 字符串或 NotaScore 对象')
  return { data, json: true }
}

export function encodeOptions({ width = 480, mode, embedFonts, layoutOptions = {} }: RenderOptions) {
  const { columnWidthMm, showHeader, pagination } = layoutOptions
  if (!Number.isFinite(width) || width <= 0) throw Error('排版宽度应为正数')
  if (columnWidthMm !== undefined && !(Number.isFinite(columnWidthMm) && columnWidthMm > 0 && columnWidthMm <= 2000))
    throw Error('栏宽应大于 0 且不超过 2000 毫米')
  return JSON.stringify({ width, columnWidthMm, mode, embedFonts, showHeader, pagination })
}

export function renderInput({ data, json }: EncodedInput, options: RenderOptions,
  draw: (data: string, json: boolean, settings: string) => string) {
  const settings = encodeOptions(options)
  return native(() => draw(data, json, settings), json ? undefined : data)
}
