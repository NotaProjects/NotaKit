import { expect, test } from '@playwright/test'
import { readFile } from 'node:fs/promises'

test('只有 Studio 注册应用，断网重启后仍可编辑、播放和转换乐谱', async ({ page, context }) => {
  await page.goto('/studio/')
  await expect(page.getByRole('main', { name: '欢迎页' })).toBeVisible()
  const client = await context.newCDPSession(page)
  const manifest = await client.send('Page.getAppManifest')
  expect(manifest.errors.filter(error => error.critical)).toEqual([])
  const definition = JSON.parse(manifest.data!)
  expect(new URL(definition.start_url, manifest.url).href).toBe(page.url())
  expect(definition.display).toBe('standalone')
  expect(definition.file_handlers[0].accept).toEqual(expect.objectContaining({
    'application/vnd.notakit.notascore+json': ['.notascore'], 'text/x-notascript': ['.nota'],
  }))
  await expect.poll(() => page.evaluate(() => navigator.serviceWorker.controller?.scriptURL))
    .toBe(new URL('sw.js', page.url()).href)

  for (const path of ['/', '/playground/']) {
    await page.goto(path)
    await expect(page.locator('link[rel=manifest]')).toHaveCount(0)
    expect(await page.evaluate(() => !!navigator.serviceWorker.controller)).toBe(false)
  }

  // 第一次使用钢琴音源和格式转换器时已断网，不能依赖访问过的页面或 HTTP 缓存。
  await client.send('Network.clearBrowserCache')
  await context.setOffline(true)
  await page.goto('/studio/')
  await page.getByRole('button', { name: '打开示例 溪边小曲' }).click()
  await page.getByRole('button', { name: '升高半音', exact: true }).click()
  await expect(page.getByRole('button', { name: '撤销', exact: true })).toBeEnabled()
  await page.getByRole('button', { name: '播放', exact: true }).click()
  await expect(page.locator('.nk-playhead')).toBeVisible()
  await page.getByRole('button', { name: '暂停', exact: true }).click()
  await page.getByRole('button', { name: '导出', exact: true }).click()
  const download = page.waitForEvent('download')
  await page.getByRole('button', { name: '下载' }).click()
  const proceed = page.getByRole('button', { name: '继续导出' })
  await expect.poll(async () => !await page.getByRole('dialog').isVisible() || await proceed.isVisible()).toBe(true)
  if (await proceed.isVisible()) await proceed.click()
  const xml = await readFile(await (await download).path(), 'utf8')
  expect(xml).toContain('<score-partwise')
  await page.keyboard.press('Control+i')
  await page.getByRole('dialog').locator('input[type=file]').setInputFiles({
    name: '小曲.abc', mimeType: 'text/plain', buffer: Buffer.from('X:1\nT:离线练习\nM:4/4\nL:1/4\nK:C\nCDEF|]'),
  })
  await page.getByRole('alertdialog').getByRole('button', { name: '放弃修改' }).click()
  await expect(page).toHaveTitle('离线练习 · Nota Studio')
})

test('系统文件启动等待引擎就绪，再沿用打开乐谱的读取和文件关联流程', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, 'launchQueue', { value: {
      async setConsumer(accept: (data: { files: FileSystemFileHandle[] }) => void) {
        const dir = await navigator.storage.getDirectory()
        const handle = await dir.getFileHandle('独奏.nota', { create: true })
        const stream = await handle.createWritable()
        await stream.write('[nota title="独奏"] C4 D4 E4 F4 |')
        await stream.close()
        accept({ files: [handle] })
      },
    } })
  })
  await page.goto('/studio/')
  await expect(page).toHaveTitle('独奏 · Nota Studio')
  await page.getByRole('button', { name: '返回欢迎页' }).click()
  await expect(page.getByRole('button', { name: '独奏.nota', exact: true })).toBeVisible()
})

test('首次写入乐谱才提醒安装，忽略后重新打开和保存也不再提醒', async ({ page }) => {
  const reminder = page.getByRole('region', { name: '安装提醒' })
  const pick = page.getByRole('button', { name: '选择位置…' })
  for (const name of ['初稿', '第二份']) {
    await page.goto('/studio/')
    await page.getByRole('button', { name: '打开示例 溪边小曲' }).click()
    await page.evaluate(async name => {
      window.dispatchEvent(Object.assign(new Event('beforeinstallprompt', { cancelable: true }), {
        prompt: async () => { throw Error('不应自动启动安装') },
      }))
      const root = await navigator.storage.getDirectory()
      let cancel = true
      Object.assign(window, { showSaveFilePicker: async () => {
        if (cancel) {
          cancel = false
          throw new DOMException('取消', 'AbortError')
        }
        return root.getFileHandle(name + '.notascore', { create: true })
      } })
    }, name)
    await page.keyboard.press('Control+s')
    await pick.click()
    await expect(pick).toBeEnabled()
    await expect(reminder).toHaveCount(0)
    await pick.click()
    await expect(page.getByText(name + '.notascore', { exact: true })).toBeVisible()
    if (name === '初稿') {
      await expect(reminder).toBeVisible()
      // 不点任何按钮，直接离开页面。
      await page.goto('about:blank')
    } else {
      await page.getByRole('button', { name: '帮助', exact: true }).click()
      await expect(page.getByRole('menuitem', { name: /安装 Nota Studio/ })).toBeVisible()
      await expect(reminder).toHaveCount(0)
    }
  }
})

test('启动时先切换到完整的新版，保留旧窗口的修改，下载失败仍可开谱', async ({ page, context }) => {
  // 在独立的源上模拟连续部署，让浏览器实际更新 Service Worker 和离线资源。
  const { preview } = await import('vite')
  const html = await readFile('dist/studio/index.html', 'utf8')
  const worker = await readFile('dist/studio/sw.js', 'utf8')
  let version = 'first'
  const server = await preview({
    configFile: false, preview: { host: '127.0.0.1', port: 0 },
    plugins: [{
      name: 'studio-update',
      configurePreviewServer(server) {
        server.middlewares.use((req, res, next) => {
          const script = req.url === '/studio/sw.js'
          if (!script && req.url !== '/studio/' && req.url !== '/studio/index.html') return next()
          res.setHeader('Cache-Control', 'no-store')
          res.setHeader('Content-Type', script ? 'text/javascript' : 'text/html; charset=utf-8')
          if (script) return res.end(worker.replace("const revision = '", "const revision = '" + version))
          if (version === 'broken') return res.writeHead(503).end()
          res.end(html.replace('<html ', '<html data-release="' + version + '" '))
        })
      },
    }],
  })
  try {
    const studio = new URL('studio/', server.resolvedUrls!.local[0]).href
    await page.goto(studio)
    await page.getByRole('button', { name: '五线谱', exact: true }).click()
    await page.keyboard.press('c')
    const notes = page.locator('rect[data-layer=staff]')
    await expect(notes).toHaveCount(1)
    await expect.poll(() => page.evaluate(() => !!navigator.serviceWorker.controller)).toBe(true)

    version = 'second'
    const fresh = await context.newPage()
    await fresh.goto(studio, { waitUntil: 'commit' })
    const welcome = fresh.getByRole('main', { name: '欢迎页' })
    await expect(welcome).toBeVisible()
    expect(await fresh.locator('html').getAttribute('data-release')).toBe('second')
    await expect(page.getByRole('img', { name: '未保存' })).toBeVisible()
    await expect(notes).toHaveCount(1)

    version = 'broken'
    await fresh.reload({ waitUntil: 'commit' })
    await expect(welcome).toBeVisible()
    await expect(fresh.locator('html')).toHaveAttribute('data-release', 'second')
  } finally {
    await server.close()
  }
})
