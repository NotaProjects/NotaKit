// 顺序对应 General MIDI 的 0–127 号 program。乐谱仅保存稳定的乐器标识。
const groups = [
  ['钢琴', 'piano 钢琴 bright-piano 明亮钢琴 electric-grand 电声大钢琴 honky-tonk 酒吧钢琴 electric-piano 电钢琴 electric-piano-2 电钢琴Ⅱ harpsichord 羽管键琴 clavinet 击弦古钢琴'],
  ['半音打击乐', 'celesta 钢片琴 glockenspiel 钟琴 music-box 八音盒 vibraphone 颤音琴 marimba 马林巴 xylophone 木琴 tubular-bells 管钟 dulcimer 扬琴'],
  ['风琴', 'organ 风琴 percussive-organ 打击风琴 rock-organ 摇滚风琴 church-organ 管风琴 reed-organ 簧风琴 accordion 手风琴 harmonica 口琴 bandoneon 班多钮琴'],
  ['吉他', 'guitar 古典吉他 steel-guitar 钢弦吉他 jazz-guitar 爵士吉他 electric-guitar 电吉他 muted-guitar 闷音吉他 overdrive-guitar 过载吉他 distortion-guitar 失真吉他 guitar-harmonics 吉他泛音'],
  ['贝司', 'bass 原声贝司 electric-bass 指弹贝司 picked-bass 拨片贝司 fretless-bass 无品贝司 slap-bass 击弦贝司 slap-bass-2 击弦贝司Ⅱ synth-bass 合成贝司 synth-bass-2 合成贝司Ⅱ'],
  ['弦乐独奏', 'violin 小提琴 viola 中提琴 cello 大提琴 contrabass 低音提琴 tremolo-strings 弦乐震音 pizzicato-strings 弦乐拨奏 harp 竖琴 timpani 定音鼓'],
  ['合奏与人声', 'strings 弦乐合奏 slow-strings 慢弦乐 synth-strings 合成弦乐 synth-strings-2 合成弦乐Ⅱ choir 合唱团 voice 人声 synth-voice 合成人声 orchestra-hit 管弦乐齐奏'],
  ['铜管', 'trumpet 小号 trombone 长号 tuba 大号 muted-trumpet 弱音小号 horn 圆号 brass 铜管合奏 synth-brass 合成铜管 synth-brass-2 合成铜管Ⅱ'],
  ['簧管', 'soprano-sax 高音萨克斯 alto-sax 中音萨克斯 tenor-sax 次中音萨克斯 baritone-sax 上低音萨克斯 oboe 双簧管 english-horn 英国管 bassoon 巴松管 clarinet 单簧管'],
  ['吹管', 'piccolo 短笛 flute 长笛 recorder 竖笛 pan-flute 排箫 bottle 瓶吹 shakuhachi 尺八 whistle 口哨 ocarina 陶笛'],
  ['合成主音', 'square 方波 saw 锯齿波 calliope 汽笛风琴 chiff 吹气 charang 查朗琴 solo-vox 独唱 fifths 五度 bass-lead 贝司主音'],
  ['合成铺底', 'new-age 新世纪 warm 温暖 polysynth 复音合成 space-choir 太空合唱 bowed 弓弦 metallic 金属 halo 光环 sweep 扫频'],
  ['合成效果', 'rain 雨声 soundtrack 音轨 crystal 水晶 atmosphere 氛围 brightness 明亮 goblins 精灵 echoes 回声 sci-fi 科幻'],
  ['民族乐器', 'sitar 锡塔尔 banjo 班卓琴 shamisen 三味线 koto 筝 kalimba 卡林巴 bagpipe 风笛 fiddle 民间提琴 shanai 唢呐'],
  ['打击乐', 'tinkle-bell 铃铛 agogo 阿戈戈鼓 steel-drums 钢鼓 woodblock 木鱼 taiko 太鼓 melodic-tom 嗵鼓 synth-drum 合成鼓 reverse-cymbal 反向镲'],
  ['特殊音效', 'fret-noise 吉他滑弦 breath 呼吸声 seashore 海浪 bird 鸟鸣 telephone 电话铃 helicopter 直升机 applause 掌声 gunshot 枪声'],
]
export const instruments = groups.flatMap(([category, list], group) => {
  const words = list.split(' ')
  return Array.from({ length: 8 }, (_, i) => ({
    id: words[2 * i], name: words[2 * i + 1], category, program: group * 8 + i,
  }))
})
