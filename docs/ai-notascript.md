# 给 AI 的 NotaScript 速查

生成或修改乐谱时，直接返回一份 UTF-8 谱码。除非用户要求解释，输出里只放谱码，省略 Markdown 围栏、说明和对象 ID。编辑已有谱子时，保留未要求修改的谱首、分部、记号和换行换页指令。保留已有的 `order` 参数，以维持同拍记号优先级。如果已有 `!voiceOrder`，保持声部声明及顺序；如果已有 `!dsAlCoda(*,B)`，保留指向未命名 Segno 的 `*`。

## 先写旋律

```text
[nota view=staff,key=C,time=4/4]
C4 D4 E4 F4 | G4/2 G4/4. R/8 |]
```

- 音符之间用空格。固定音名加八度，中央 C 为 `C4`，升降写 `F#4`、`Bb3`，还原写 `Fn4`。简谱也写实际音高，谱首用 `view=jianpu`，简五对照用 `view=mixed`。
- 默认四分音符。`G4/2` 是二分音符，`G4/8` 是八分音符，`G4/4.` 是附点四分音符。`R` 是休止符，不能写 `R4`。和弦用 `<C4 E4 G4>/2`。竖线分小节，`|]` 结束。
- 每个声部独立数拍。4/4 每小节合计一个全音符，6/8 合计六个八分音符。三连音 `!triplet{C4/8 D4/8 E4/8}` 共占一拍四分音符。延音线 `C4 ~ C4` 连接同音，圆滑线用 `!slur{C4 D4}`。
- `R/4` 印休止，`!hidden R/4` 隐藏休止，`!skip/4` 空过一拍，`_/4` 留出作答空间。`!barRest` 是整小节休止，`!empty` 是没有事件的空小节。

## 加歌词、分部和版式

```text
[nota time=2/4]
!part("独唱"){
  !barNumber("12a") !lyric("Hel",position=begin) C4 !lyric("lo",position=end) D4 |
  !lyric("春"){E4 F4}
}
```

```text
[nota time=4/4]
!group(brace,1,2)
!part("钢琴"){
  !staff(upper,treble){!mf !triplet(bracket=false){C4/8 D4/8 E4/8} G4 R/2}
  !staff(lower,bass){C3/2 G2/2}
}
```

曲中用 `!toTime(none)` 取消拍号。复合指法可写 `!finger("1-3") C4`。分部或声部有明确乐器时可写 `!part("弦乐",instrument=violin)` 或 `!voice(low,instrument=cello)`。声部省略乐器时跟随分部。保留已有的乐器标识。分部名写在 `!part`，谱表名写在 `!staff`，同一谱表的独立声部用 `!voice`。歌词用双引号，多段可写 `!lyric("春","山")`。只有需要强制排版时才在小节线后加 `!lineBreak` 或 `!pageBreak`。

## 检查并修正

调用 [validateScript](core.md#乐谱校验与计拍)。`valid` 为 `false` 时按 `error.line` 和 `error.column` 修正，两个值都从 1 开始。`valid` 为 `true` 时检查 `issues`，按 `bar` 对应的小节和 `voice` 对应的声部分别处理。遇到 `Underfull` 先核对时值和弱起，遇到 `Overfull` 先查附点、连音和小节线。保留有意的考试留空。修正后重新校验整谱。

更多写法见[完整语法](music-syntax.md)。
