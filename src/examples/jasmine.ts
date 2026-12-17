// 江苏民歌《茉莉花》开头两句相同。教材第 16 页：
// https://lywgyxx.szftedu.cn/xkjc/yinyue/202209/P020220910587435677420.pdf#page=16
const phrase = `!lyric("好") F#4 !lyric("一") F#4/8 !lyric("朵") A4/8 |
!lyric("美"){!slur{B4/8 D5/8}} !lyric("丽") D5/8 !lyric("的") B4/8 |
!lyric("茉") A4 !lyric("莉"){!slur{A4/8 B4/8}} |
!lyric("花") A4 R`

export const jasmine = `[nota time=2/4,key=D]
${phrase} |]`

export const jasmineJianpu = `[nota view=jianpu,time=2/4,key=D,title="茉莉花",subtitle="江苏民歌选段"]
${phrase} |
!lineBreak ${phrase} |]`
