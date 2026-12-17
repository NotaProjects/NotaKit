import { convert, check } from '../core/diagnostics.js'
import type { NotaScore } from '../core/model.js'
import { decode } from '../shared/decode.js'
import { points, fontSpec, setFont } from '../shared/fonts.js'
import { fanqiePointScale, readFanqiePage, fanqiePage } from './pages.js'
import { readNumbered } from './reader.js'
import { writeNumbered } from './writer.js'

function parseJSON(text: string, name: string) {
  try { return JSON.parse(text) } catch { throw Error('无法读取番茄简谱' + name + ' JSON') }
}

export const importFanqie = (input: string | Uint8Array) =>
  convert('fanqie', (r) => {
    const text = decode(input)
    if (!text.trimStart().startsWith('{')) return readNumbered(text, r)
    const project = parseJSON(text, '项目')
    check(typeof project.code === 'string', '番茄简谱项目缺少 code 谱文')
    const score = readNumbered(project.code, r)
    r.location = {}
    if (project.custom_code) r.warn('番茄自定义图形未导入')
    const config = typeof project.page_config === 'string' ? parseJSON(project.page_config, '页面设置') : project.page_config
    if (config == null) return score
    check(typeof config === 'object' && !Array.isArray(config), '番茄简谱页面设置须为对象')
    readFanqiePage(score, config, r)
    const scale = fanqiePointScale(score.print)
    const px = (key: string) => (config[key] == null ? undefined : Number(config[key]) * scale)
    const family = (key: string) => (typeof config[key] === 'string' ? config[key] : undefined)
    setFont(score, 'title', fontSpec(r, family('biaoti_font'), px('biaoti_size')), r)
    setFont(score, 'subtitle', fontSpec(r, family('biaoti_font'), px('fubiaoti_size')), r)
    setFont(score, 'lyric', fontSpec(r, family('geci_font'), px('geci_size')), r)
    if (config.shuzi_font) r.warn('番茄数字为专用图形，沿用简谱数字字体')
    if (
      Object.keys(config).some(
        (key) =>
          ![
            'page',
            'margin_top',
            'margin_bottom',
            'margin_left',
            'margin_right',
            'biaoti_font',
            'geci_font',
            'biaoti_size',
            'fubiaoti_size',
            'geci_size',
            'shuzi_font',
          ].includes(key),
      )
    )
      r.warn('未导入番茄项目的部分间距或其他设置')
    return score
  })

export const exportFanqie = (score: NotaScore) =>
  convert('fanqie', (r) => {
    if (score.print.paper) r.warn('番茄纯脚本不含纸张和页边距，请导出番茄简谱项目')
    if (Object.keys(score.print.fonts ?? {}).length)
      r.warn('番茄纯脚本不含字体，请导出番茄简谱项目以保留支持的样式')
    return writeNumbered(score, r, false)
  })

export const exportFanqieProject = (score: NotaScore) =>
  convert('fanqie', (r) => {
    const fonts = score.print.fonts ?? {}
    const { title, subtitle, lyric } = fonts
    const config = fanqiePage(score.print, r)
    const family = title?.family ?? subtitle?.family
    if (family) config.biaoti_font = family
    if (lyric?.family) config.geci_font = lyric.family
    if (title?.family !== subtitle?.family && family) r.warn('番茄标题和副标题共用字体名称')
    for (const [key, font] of [
      ['biaoti_size', title],
      ['fubiaoti_size', subtitle],
      ['geci_size', lyric],
    ] as const) {
      const pt = points(font?.size)
      if (pt) config[key] = String(Number((pt / fanqiePointScale(score.print)).toFixed(6)))
    }
    if (
      Object.entries(fonts).some(
        ([role, font]) =>
          !['title', 'subtitle', 'lyric'].includes(role) || font.bold !== undefined || font.italic !== undefined,
      )
    )
      r.warn('番茄项目仅保留标题、副标题与歌词的字体名称和字号')
    return JSON.stringify({
      name: score.title ?? '',
      code: writeNumbered(score, r, false),
      page_config: JSON.stringify(config),
    })
  })
