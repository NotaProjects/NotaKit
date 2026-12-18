import type { ScoreTarget, Signature } from '../../../headless/commands/signatureCommands'
export type { Signature }
export const markGroups = { dynamic: '力度', tempo: '速度与表情', playing: '奏法与装饰', repeats: '反复与跳转', blanks: '留空与标注',
  notes: '音符', rhythm: '节奏与连线', bars: '谱号与小节', harmony: '和声与歌词', voices: '谱表与声部'
} as const
export type QuickPage = keyof typeof markGroups
export type KeyboardTool = 'lyrics' | 'tuplet' | 'finger' | QuickPage
export type ToolbarPage = 'marks' | 'display' | 'help' | KeyboardTool

export function openTool(page: ToolbarPage): ToolPage {
  switch (page) {
    case 'help':
    case 'display':
    case 'marks':
    case 'lyrics':
    case 'finger':
    case 'tuplet':
      return { kind: page }
    default:
      return { kind: 'marks', category: markGroups[page] }
  }
}

export type ToolPage = ScoreTarget & {
  /** 宿主接管调号、拍号、谱号候选值时，面板不直接修改乐谱。 */
  chooseSignature?: (value: string, cancel: boolean) => void
  /** 独立面板由宿主提供设置导航时，只显示指定设置的内容。 */
  settingsSection?: 'display' | 'header' | 'fonts' | Signature
  category?: string
  /** 直接使用当前分类作为窗口标题，隐藏分类切换栏。 */
  singleCategory?: boolean
  /** 打开符号库时预选的记号，使用 markCatalog 中当前分类下的键。 */
  markName?: string
  kind: Signature | 'lyrics' | 'display' | 'marks' | 'tuplet' | 'help' | 'barline' | 'annotation' | 'finger' | 'metronome'
  picking?: boolean
}
