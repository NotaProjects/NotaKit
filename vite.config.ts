import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'
import { versionDefines } from './scripts/version'
import { studioPwa } from './studio/pwa/build'

export default defineConfig({
  base: './',
  worker: { format: 'es', rollupOptions: { output: { entryFileNames: 'studio/workers/[name]-[hash].js' } } },
  define: versionDefines,
  build: {
    rollupOptions: {
      input: ['index.html', 'playground/index.html', 'studio/index.html'],
      // 各页面共享编辑会话和公开 API，避免拆包后循环引用。
      output: { manualChunks: { notakit: ['src/editor/api.ts', 'src/editor/useNotaEditor.ts'] } },
    },
  },
  publicDir: '.generated/public',
  plugins: [vue(), studioPwa()],
  resolve: {
    alias: {
      '@engine': fileURLToPath(new URL('./.generated', import.meta.url)),
      '@notakit/core': fileURLToPath(new URL('./src/browser.ts', import.meta.url)),
      '@notakit/vue/style.css': fileURLToPath(new URL('./src/editor/styles/editor.css', import.meta.url)),
      '@notakit/vue': fileURLToPath(new URL('./src/index.ts', import.meta.url)),
      '@notakit/formats': fileURLToPath(new URL('./formats', import.meta.url)),
      '@notakit/polyphone': fileURLToPath(new URL('./polyphone/index.ts', import.meta.url)),
      '@notakit/audio-resources': fileURLToPath(new URL('./audio-resources/index.ts', import.meta.url)),
      '@notakit/audio': fileURLToPath(new URL('./src/audio/index.ts', import.meta.url)),
    },
  },
  test: { setupFiles: ['tests/setup.ts'], include: ['tests/**/*.test.ts'] },
})
