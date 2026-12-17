import { getEngine, loadEngine } from './host'
import { decodeLayout } from './layout'
import { scoreSvg, standalone } from './svg'
import { encodeInput, renderInput, type EncodedInput, type RenderInput, type RenderOptions } from './input'

export function renderFragment(input: EncodedInput, options: RenderOptions, positions = false) {
  return decodeLayout(renderInput(input, options, (data, json, settings) =>
    getEngine().render(data, json, settings, positions)))
}

/** 从 NotaScore 或 NotaScript 直接生成连续谱面，无需挂载组件。 */
export async function renderSvg(input: RenderInput, options: RenderOptions = {}): Promise<string> {
  await loadEngine()
  const fragment = renderFragment(encodeInput(input), options)
  return options.embedFonts === false ? fragment.svg : standalone(scoreSvg(fragment))
}
