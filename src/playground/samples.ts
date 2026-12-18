import { jasmineJianpu } from '../examples/jasmine'
import mozart from '../examples/mozart-k265.nota?raw'

export const blank = '[nota view=mixed,time=4/4]'

const starLine = 'C4 C4 G4 G4 | A4 A4 G4/2 | F4 F4 E4 E4 | D4 D4 C4/2'
const bridge = 'G4 G4 F4 F4 | E4 E4 D4/2'
const theme = [starLine, bridge + ' | ' + bridge, starLine]
const words = ['一闪一闪亮晶晶满天都是小星星', '挂在天空放光明好像许多小眼睛', '一闪一闪亮晶晶满天都是小星星']
const song = theme.map((line, i) => {
  let index = 0
  return line.replace(/[A-G]4/g, note => `!lyric("${words[i][index++]}") ${note}`)
}).join(' |\n!lineBreak ') + ' |]'

const piano = `
!group(brace){
  !staff(upper,treble){
    !tempo(108) !mp E4/8 G4/8 C5 D5/8 E5/8 G4 |
    !cresc{A4 C5/8 D5/8 E5 G5} |
    !mf !grace{F5/16} E5/4. D5/8 C5 A4 |
    !dim{D5 B4 G4/2} |
    !tempo(96) !mp <E4 G4 C5>/1 |]
  }
  !staff(lower,bass){
    !p C3 G3 E4 G3 |
    A2 E3 C4 E3 |
    F2 C3 A3 C3 |
    G2 D3 <F3 B3> D3 |
    <C3 G3>/1 |]
  }
}`

// 每段沿用主题的十二小节结构，终段另起一页，其余由版心高度决定分页。
const variations = [
  ['主题', starLine, bridge],
  ['变奏一', 'C4/8 D4/8 C4 G4/8 A4/8 G4 | A4/8 B4/8 A4 G4/2 | F4/8 G4/8 F4 E4/8 F4/8 E4 | D4/8 E4/8 D4 C4/2',
    'G4/8 A4/8 G4 F4/8 G4/8 F4 | E4/8 F4/8 E4 D4/2'],
  ['变奏二', 'C4/4. E4/8 G4/4. E4/8 | A4/4. F4/8 G4/2 | F4/4. D4/8 E4/4. C4/8 | D4/4. G4/8 C4/2',
    'G4/4. E4/8 F4/4. D4/8 | E4/4. C4/8 D4/2'],
  ['变奏三', 'C4 E4 G4 C5 | A4 F4 G4/2 | F4 A4 E4 G4 | D4 B3 C4/2', 'G4 B4 F4 A4 | E4 G4 D4/2'],
  ['尾声', '<C4 E4>/2 <E4 G4>/2 | <F4 A4>/2 <E4 G4>/2 | <D4 F4>/2 <C4 E4>/2 | <B3 D4>/2 <G3 C4>/2',
    '<E4 G4>/2 <D4 F4>/2 | <C4 E4>/2 <B3 D4>/2'],
].map(([name, a, b], i) => {
  const start = i === 0 ? '!tempo(108)' : name === '尾声' ? '!pageBreak !tempo(80)' : '!lineBreak'
  return `${start} !label("${name}") ${a} |
!lineBreak ${b} | ${b} |
!lineBreak ${a}`
}).join(' |\n')

export const defaultSample = '小星星（简五对照）'
export const sampleGroups = {
  '无页 · 旋律与歌曲': {
    [defaultSample]: '[nota view=mixed,time=4/4,title="小星星"]\n' + song,
    '欢乐颂（五线谱）': `[nota time=4/4,title="欢乐颂",composer="贝多芬"]
!mf E4 E4 F4 G4 | G4 F4 E4 D4 | C4 C4 D4 E4 | E4/4. D4/8 D4/2 |
!lineBreak E4 E4 F4 G4 | G4 F4 E4 D4 | C4 C4 D4 E4 | D4/4. C4/8 C4/2 |
!lineBreak !p D4 D4 E4 C4 | D4 E4/8 F4/8 E4 C4 | D4 E4/8 F4/8 E4 D4 | C4 D4 G3/2 |
!lineBreak !f E4 E4 F4 G4 | G4 F4 E4 D4 | C4 C4 D4 E4 | D4/4. C4/8 C4/2 |]`,
    '茉莉花（简谱）': jasmineJianpu,
    '生日快乐（带歌词）': `[nota time=3/4,title="生日快乐"]
!pickup !lyric("祝") G4/8 !lyric("你") G4/8 | !lyric("生") A4 !lyric("日") G4 !lyric("快") C5 |
!lyric("乐") B4/2 !lyric("祝") G4/8 !lyric("你") G4/8 | !lyric("生") A4 !lyric("日") G4 !lyric("快") D5 |
!lyric("乐") C5/2 !lyric("祝") G4/8 !lyric("你") G4/8 |
!lineBreak !lyric("生") G5 !lyric("日") E5 !lyric("快") C5 | !lyric("乐"){B4 A4} !lyric("祝") F5/8 !lyric("你") F5/8 |
!lyric("生") E5 !lyric("日") C5 !lyric("快") D5 | !lyric("乐") C5/2 |]`,
  },
  '无页 · 专业制谱': {
    钢琴小品: '[nota time=4/4,title="晨光"]' + piano,
    二声部练习: `[nota time=4/4]
!voice(高声部){E4 F4 G4 A4 | B4/2 G4/2 | A4 G4 F4 D4 | E4/1 |]}
!voice(低声部){C4/2 E4/2 | G4 F4 E4 D4 | F4/2 B3/2 | C4/1 |]}`,
    和弦与指法: '[nota time=4/4] !finger(1) !finger(3,note=2) !finger(5,note=3) <C4 E4 G4>/2 <D4 F4 A4>/2 | <E4 G4 B4>/2 <F4 A4 C5>/2 | <E4 G4 B4>/2 <D4 F4 A4>/2 | <C4 E4 G4>/1 |]',
    单线谱节奏: '[nota view=single,time=4/4] X X/8 X/8 R X | X/4. X/8 X/2 | X/8 X/8 X X/8 X/8 X | X X X/2 |]',
  },
  '无页 · 教学与考试': {
    旋律补写: '[nota time=2/4,width=150mm,lineGap=2mm] C4/8 D4/8 E4/8 F4/8 | !label("①") _ | !label("②") _ | !lineBreak !label("③") _ | !label("④") _ |]',
    节奏填空: '[nota view=single,time=4/4] X X/8 X/8 _/2 | X/4. _/8 X/2 | _ | X X X/2 |]',
    音程与和弦: '[nota time=4/4] !label("①") <C4 E4>/1 | !label("②") <D4 A4>/1 | !label("③") <F4 A4 C5>/1 | !label("④") <G4 B4 D5 F5>/1 |]',
    乐理符号: '!symbol(quarterNote) !symbol(eighthNote) !symbol(eighthNote) !symbol(quarterRest)',
  },
  '分页 · 乐谱排版': {
    'A4 歌曲谱 · 小星星': '[nota paper=A4,view=mixed,time=4/4,title="小星星",composer="法国民歌"]\n' + song,
    'A4 钢琴谱 · 晨光': '[nota paper=A4,time=4/4,title="晨光"]' + piano,
    'A4 莫扎特 · 小星星变奏曲 K.265': mozart,
    'A4 多页乐谱 · 小星星变奏练习': '[nota paper=A4,view=mixed,time=4/4,title="小星星变奏练习"]\n' + variations + ' |]',
    'A4 空白五线谱': '[nota paper=A4,lineGap=2mm,hide=(clef,barlines),barNumbers=off] ' + Array(14).fill('_').join(' | !lineBreak '),
  },
}

export const samples: Record<string, string> = Object.assign({}, ...Object.values(sampleGroups))

export const syntaxSamples = {
  两小节旋律: blank + ' C4 C4 G4 G4 | A4 A4 G4/2',
  标题与署名: '[nota view=mixed,time=4/4,title="春日小调",subtitle="两小节练习",lyricist="小林",composer="小舟",arranger="小青",credit="课堂练习版"] C4 D4 E4 G4 | A4 G4 C4/2 |]',
  和弦指法: '[nota view=mixed,time=4/4] !finger(5) !finger(1,note=2) !finger(3,note=3) <G4 C4 E4>/2 <A4 D4 F4>/2 |]',
  声部轮选: '[nota time=4/4] !voice(高声部){G4/2 A4/2} !voice(低声部){G4/2 E4/2}',
  和弦与双段歌词:
    blank +
    ' !mf !lyric("一","满") C3 !lyric("闪","天") C#4 !slur{!lyric("一","都") G4/4. !lyric("闪","是") G4/8 | !lyric("亮","小") Ab4} !lyric("晶","星") <A4 C5> !lyric("晶","星") G5/2',
  两种斜线符头:
    '[nota time=4/4] !head(slash) B4 !head(slash) B4 !head(slash) B4/2 | !head(slashDiamond) B4 !head(slashDiamond) B4 !head(slashDiamond) B4/2 |]',
  一个小节: blank + ' C4 C4 G4 G4',
  单音: blank + ' C4',
  空白谱表: blank,
  空白答题谱: '[nota width=150mm,lineGap=2mm]',
  音高与时值: '[nota time=4/4]\nC4 D4 E4/2 | G4/8 A4/8 G4 E4/2 |]',
  三连音: '[nota time=4/4]\n!triplet{C4/8 D4/8 E4/8} G4 E4/2 |]',
  转调与变拍:
    '[nota view=mixed,key=C,time=4/4]\n!allegro !tempo(120) !mf C4 D4 E4 F4 |\n!toKey(G) !toTime(3/4) !slur{G4 A4 B4} | !p <G4 B4 D5>/2. |]',
  反复与尾声: '[nota time=2/4]\nC4 D4 | !segno E4 F4 | G4 A4 !toCoda |\nB4 G4 !dsAlCoda | !coda C5/2 |]',
  第一房与第二房: '[nota time=4/4]\n|: C4 D4 E4 F4 | [1 G4 G4 G4/2] :| [2 C5/1] |]',
  钢琴谱:
    '[nota time=4/4]\n!group(brace){\n  !staff(upper,treble){ !voice(top){ C5 D5 E5 F5 | G5/1 |] } !voice(inner){ G4/2 A4/2 | B4/1 |] } }\n  !staff(lower,bass){ <C3 G3>/1 | <G2 D3>/1 |] }\n}',
  考试留空: '[nota time=4/4] C4 D4 _/4 F4 | _ | G4 G4 G4/2 |]',
  试题标注: '[nota view=staff,time=4/4] !circle{C4 D4} !space(20mm) !bracket{E4 F4} | !figures("6","4") G4/2 _/2 |]',
  简五连音: '[nota view=mixed,time=4/4] !triplet{C4/8 D4/8 E4/8} !courtesy F#4 !beam{G4/8 A4/8 B4/8 C5/8} |]',
  跨谱表: '[nota time=4/4] !group(brace){!staff(upper,treble){C5/1} !staff(lower,bass){!slur{G3 !onStaff(upper){C4 E4} G3}}}',
  简谱与歌词:
    '[nota view=jianpu,time=4/4]\n!chord("C") !lyric("春","山") <C4 E4 G4>/2 !lyric("风","水"){A4 G4} | !chord("G7") !lyric("来","长") D4/1 |]',
}
