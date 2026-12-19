import { createHash } from 'node:crypto'
import { readFileSync } from 'node:fs'
import { posix } from 'node:path'
import { fileURLToPath } from 'node:url'
import { normalizePath, type Plugin } from 'vite'

const root = new URL('../', import.meta.url)
const entry = normalizePath(fileURLToPath(new URL('index.html', root)))

export function studioPwa(): Plugin {
  return {
    name: 'nota-studio-pwa',
    apply: 'build',
    generateBundle: {
      order: 'post',
      handler(_, bundle) {
        const page = Object.values(bundle).find(item => item.type === 'chunk' && item.facadeModuleId === entry)
        if (!page) return

        // 从 Studio 入口追踪静态和按需加载的依赖。首页和 Playground 专用资源不进入缓存。
        const files = new Set<string>()
        const optional = new Set<string>()
        for (const name of Object.keys(bundle)) if (name.startsWith('studio/workers/polyphone-worker-')) optional.add(name)
        function include(name: string) {
          if (files.has(name)) return
          const item = bundle[name]
          if (!item) throw Error('找不到 Studio 离线资源 ' + name)
          if (item.type === 'chunk' && item.facadeModuleId?.endsWith('/polyphone/index.ts')) {
            optional.add(name)
            item.viteMetadata?.importedAssets.forEach(asset => optional.add(asset))
            return
          }
          files.add(name)
          if (item.type === 'asset') return
          item.imports.forEach(include)
          item.dynamicImports.forEach(include)
          item.viteMetadata?.importedCss.forEach(include)
          item.viteMetadata?.importedAssets.forEach(include)
        }
        include('studio/index.html')
        include(page.fileName)

        const worker = readFileSync(new URL('pwa/worker.js', root), 'utf8')
        const hash = createHash('sha256').update(worker)
        for (const name of ['manifest.webmanifest', 'pwa/icon.svg', 'pwa/icon-192.png', 'pwa/icon-512.png']) {
          const source = readFileSync(new URL(name, root))
          const fileName = 'studio/' + name
          this.emitFile({ type: 'asset', fileName, source })
          files.add(fileName)
          hash.update(source)
        }
        const paths = [...files].sort().map(name => posix.relative('studio', name))
        const html = bundle['studio/index.html']
        if (html.type !== 'asset') throw Error('找不到 Studio 入口页面')
        const assets = JSON.stringify(paths)
        const sounds = JSON.stringify([...optional].map(name => posix.relative('studio', name)))
        const revision = hash.update(html.source).update(assets).update(sounds).digest('hex').slice(0, 16)
        this.emitFile({
          type: 'asset', fileName: 'studio/sw.js',
          source: `const revision = '${revision}'\nconst assets = ${assets}\nconst sounds = ${sounds}\n${worker}`,
        })
      },
    },
  }
}
