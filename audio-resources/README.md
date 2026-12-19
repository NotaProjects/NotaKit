# @notakit/audio-resources

在支持 OPFS 的 HTTPS 或 localhost 页面中，按来源保存音源。无需安装 PWA。导入仅写入当前浏览器；清除站点数据会删除文件。保留原件以便恢复。

```ts
import { createLibrary } from '@notakit/audio-resources'

const library = createLibrary(async entry => (await import('@notakit/polyphone')).polyphone)
const resource = await library.add(file.name, [{ path: file.name, data: file }])
const saved = await library.list()
const bank = await library.open(resource.id)
player.setInstrument(voiceId, bank.instrument(bank.presets[0]))
```

工厂接收入口路径，可按格式返回任意实现 @notakit/audio 的 SoundEngine。list 只读清单。add 验证预设后整库保存；多个声部对同一 id 调用 open 共享实例。release(id) 释放内存并保留文件；remove(id) 同时移除本机文件；dispose() 释放全部实例。先停止播放并解除使用该音源的声部与节拍器。SFZ 传入整个目录的相对路径和 Blob，入口与关联采样须保持原来的相对位置。
