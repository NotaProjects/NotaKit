import { execFileSync } from 'node:child_process'
import { copyFileSync, existsSync, readdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs'
import { basename, dirname, join, relative, resolve } from 'node:path'
import { build } from 'vite'
import vue from '@vitejs/plugin-vue'
import { packageLicenses } from './licenses.mjs'
import { packageVersion, versionDefines } from './version.ts'

const target = process.argv[2]
if (!['core', 'editor', 'vue'].includes(target)) throw Error('请选择 core、editor 或 vue')
const isVue = target === 'vue'
const isEditor = target === 'editor'
const entry = isEditor ? 'src/headless/browser.ts' : isVue ? { index: 'src/index.ts', view: 'src/view.ts' } : 'src/browser.ts'
const outDir = '.generated/' + target

// Vite 的库模式会内联资源。保留静态导入，让接入项目根据自己的 base 生成 URL。
// .txt 让开发服务器也把字形表视为独立资源，避免预构建时把 JSON 当成 JS 对象。
function runtimeAssets() {
  const emitted = new Set()
  return {
    name: 'notakit-runtime-assets',
    enforce: 'pre',
    resolveId(id, importer) {
      if (!importer) return
      const bindings = id === '@engine/nota_wasm'
      if (!bindings && !id.includes('?url')) return
      const path = id.split('?')[0]
      const name = bindings ? 'nota_wasm.js' : basename(path)
      const url = bindings ? '' : '?url&no-inline'
      if (path.includes('/licenses/')) return { id: './licenses/' + name + url, external: true }
      const file = id.startsWith('@engine/') ? join('.generated', name) : resolve(dirname(importer), path)
      const fileName = 'assets/' + name.replace(/\.json$/, '.txt')
      if (!emitted.has(fileName)) {
        this.emitFile({ type: 'asset', fileName, source: readFileSync(file) })
        emitted.add(fileName)
      }
      return { id: './' + fileName + url, external: true }
    },
  }
}

await build({
  configFile: false,
  define: versionDefines,
  publicDir: false,
  plugins: [runtimeAssets(), isVue && vue()],
  build: {
    outDir,
    cssCodeSplit: isVue,
    lib: { entry, formats: ['es'], fileName: (_, name) => (isVue ? name : 'index') + '.js' },
    rollupOptions: { external: isVue ? ['vue'] : [] },
  },
})

if (!isVue) {
  const bindings = isEditor ? 'nota_wasm' : 'nota_node'
  await build({
    configFile: false,
    publicDir: false,
    build: {
      ssr: isEditor ? 'src/headless/node.ts' : 'src/node.ts',
      outDir,
      emptyOutDir: false,
      rollupOptions: {
        external: ['node:fs/promises', '@engine/' + bindings],
        output: { format: 'es', entryFileNames: 'node.js', paths: { ['@engine/' + bindings]: './assets/' + bindings + '.js' } },
      },
    },
  })
  // 编辑包在两种环境共用含 Session 的浏览器绑定，已由 runtimeAssets 写入。
  if (!isEditor) {
    for (const file of ['nota_node.js', 'nota_node_bg.wasm'])
      copyFileSync(join('.generated', file), join(outDir, 'assets', file))
  }
}

execFileSync(isVue ? 'vue-tsc' : 'tsc', ['-p', isVue ? 'tsconfig.lib.json' : 'tsconfig.' + target + '.json'], { stdio: 'inherit' })
if (isVue) {
  // Vite 将公共样式命名为共享组件名。对外提供单独的展示样式和包含它的完整样式。
  const shared = readdirSync(outDir).filter(name => name.endsWith('.css') && name !== 'index.css')
  if (shared.length !== 1) throw Error('无法识别 NotaView 样式')
  renameSync(join(outDir, shared[0]), join(outDir, 'view.css'))
  renameSync(join(outDir, 'index.css'), join(outDir, 'style.css'))
  writeFileSync(join(outDir, 'style.css'), ['view.css', 'style.css'].map(file =>
    readFileSync(join(outDir, file), 'utf8')).join('\n'))
}
if (isVue || isEditor) {
  // wasm-bindgen 的声明包含 Symbol.dispose，接入方可继续使用 ES2022 目标。
  let declarations = readFileSync('.generated/nota_wasm.d.ts', 'utf8')
  if (isEditor) {
    // 只需会话和引擎的类型。绑定的网络初始化函数引用 DOM，不能泄漏到纯 Node 消费端。
    const { default: ts } = await import('typescript')
    const source = ts.createSourceFile('nota_wasm.d.ts', declarations, ts.ScriptTarget.Latest)
    declarations = source.statements.filter(ts.isClassDeclaration).map(node => node.getText(source)).join('\n')
  }
  writeFileSync(join(outDir, 'assets/nota_wasm.d.ts'),
    '/// <reference lib="esnext.disposable" />\n' + declarations)
  const types = join(outDir, 'types')
  if (isVue) writeFileSync(join(types, 'style.css.d.ts'), 'export {}\n')
  for (const path of readdirSync(types, { recursive: true })) {
    if (!path.endsWith('.d.ts')) continue
    const file = join(types, path)
    const bindings = relative(dirname(file), join(outDir, 'assets/nota_wasm')).replaceAll('\\', '/')
    const dts = readFileSync(file, 'utf8')
    let adjusted = dts.replaceAll('@engine/nota_wasm', bindings).replace(/^import ['"].*\.css['"];\s*$/gm, '')
    // NodeNext 要求声明内的相对引用也指向完整 ESM 路径，包括 import() 内的类型。
    if (isEditor) {
      adjusted = adjusted.replace(/(from\s+|import\()(['"])(\.\.?\/[^'"]+)\2/g,
        (original, prefix, quote, source) => {
          if (source.endsWith('.js')) return original
          const suffix = existsSync(resolve(dirname(file), source + '.d.ts')) ? '.js' : '/index.js'
          return prefix + quote + source + suffix + quote
        })
    }
    if (adjusted !== dts) writeFileSync(file, adjusted)
  }
}
packageLicenses(outDir, isVue)
copyFileSync('LICENSE', join(outDir, 'LICENSE'))
copyFileSync('THIRD_PARTY.md', join(outDir, 'THIRD_PARTY.md'))
// 核心包的两个入口共用声明，避免暴露浏览器 DOM 和 WASM 的内部类型。
const declaration = isEditor ? './types/headless/browser.d.ts' : isVue ? './types/index.d.ts' : './types/node.d.ts'
const pkg = {
  name: '@notakit/' + target,
  ...packageVersion,
  private: true,
  license: 'Apache-2.0',
  type: 'module',
  types: declaration,
  exports: {
    '.': { types: declaration, import: './index.js' },
  },
}
if (isVue) {
  pkg.exports['./view'] = { types: './types/view.d.ts', import: './view.js' }
  pkg.exports['./view.css'] = { types: './types/style.css.d.ts', default: './view.css' }
  pkg.exports['./style.css'] = { types: './types/style.css.d.ts', default: './style.css' }
  pkg.sideEffects = ['**/*.css']
  pkg.peerDependencies = { vue: '^3.5.0' }
} else {
  pkg.exports['.'] = { types: declaration, browser: './index.js', node: './node.js', default: './index.js' }
}
writeFileSync(join(outDir, 'package.json'), JSON.stringify(pkg, null, 2) + '\n')
