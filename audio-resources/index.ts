import type { BankFile, Preset, SoundBank, SoundEngine } from '@notakit/audio'

export interface Resource {
  id: string
  entry: string
  size: number
  presets: readonly Preset[]
}
interface Manifest extends Resource { paths: string[] }

async function root() {
  if (!navigator.storage?.getDirectory) throw Error('本地音源需要支持文件存储的浏览器，请使用 HTTPS 或 localhost')
  return (await navigator.storage.getDirectory()).getDirectoryHandle('notakit-audio', { create: true })
}

async function read(dir: FileSystemDirectoryHandle, name: string) {
  return (await dir.getFileHandle(name)).getFile()
}
async function write(dir: FileSystemDirectoryHandle, name: string, data: Blob | string) {
  const writer = await (await dir.getFileHandle(name, { create: true })).createWritable()
  try {
    await writer.write(data)
    await writer.close()
  } catch (e) {
    await writer.abort().catch(() => {})
    throw e
  }
}
async function manifest(dir: FileSystemDirectoryHandle): Promise<Manifest> {
  return JSON.parse(await (await read(dir, 'manifest.json')).text())
}

/** 每个音源一个目录，用户提供的路径仅用于合成器内的只读文件系统。 */
export function createLibrary(getEngine: (entry: string) => Promise<SoundEngine>) {
  const opened = new Map<string, Promise<SoundBank>>()
  function release(id: string) {
    const bank = opened.get(id)
    opened.delete(id)
    void bank?.then(b => b.dispose(), () => {})
  }
  async function load(id: string) {
    const dir = await (await root()).getDirectoryHandle(id)
    const { entry, paths } = await manifest(dir)
    const files: BankFile[] = []
    for (const [i, path] of paths.entries()) files.push({ path, data: await read(dir, String(i)) })
    return (await getEngine(entry)).open(entry, files)
  }
  return {
    async list() {
      const result: Resource[] = []
      const folder = await root()
      const dirs = folder as FileSystemDirectoryHandle & { values(): AsyncIterable<FileSystemHandle> }
      for await (const dir of dirs.values()) {
        if (dir.kind !== 'directory') continue
        try {
          const { entry, size, presets } = await manifest(await folder.getDirectoryHandle(dir.name))
          result.push({ id: dir.name, entry, size, presets })
        } catch (e) {
          if (!(e instanceof DOMException && e.name === 'NotFoundError')) throw e
        }
      }
      return result.sort((a, b) => a.entry.localeCompare(b.entry))
    },
    async add(entry: string, files: readonly BankFile[]): Promise<Resource> {
      if (!files.length || new Set(files.map(f => f.path)).size !== files.length) throw Error('请选择路径不重复的音源文件')
      const folder = await root()
      const id = crypto.randomUUID()
      const bank = await (await getEngine(entry)).open(entry, files)
      const resource = { id, entry, size: files.reduce((s, f) => s + f.data.size, 0), presets: bank.presets }
      bank.dispose()
      const dir = await folder.getDirectoryHandle(id, { create: true })
      try {
        for (const [i, f] of files.entries()) await write(dir, String(i), f.data)
        // 所有采样成功写入后再使资源可见。
        await write(dir, 'manifest.json', JSON.stringify({ ...resource, paths: files.map(f => f.path) }))
        return resource
      } catch (e) {
        await folder.removeEntry(id, { recursive: true }).catch(() => {})
        throw e
      }
    },
    open(id: string) {
      let task = opened.get(id)
      if (!task) {
        task = load(id).catch(e => {
          if (opened.get(id) === task) opened.delete(id)
          if (e instanceof DOMException && e.name === 'NotFoundError') throw Error('音源文件缺失，请重新导入或选择内置音色')
          throw e
        })
        opened.set(id, task)
      }
      return task
    },
    release,
    async remove(id: string) {
      await (await root()).removeEntry(id, { recursive: true })
      release(id)
    },
    dispose() { for (const id of opened.keys()) release(id) },
  }
}
