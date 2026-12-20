import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'
import { versionDefines } from './scripts/version'

export default defineConfig({
  plugins: [vue()],
  define: versionDefines,
  resolve: { alias: { '@engine': fileURLToPath(new URL('./.generated', import.meta.url)) } },
  test: { setupFiles: ['tests/setup.ts'], include: ['tests/**/*.test.ts'] },
})
