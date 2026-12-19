import { test, before, after } from 'node:test'
import assert from 'node:assert/strict'
import { build } from 'vite'
import { readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import vue from '@vitejs/plugin-vue'
import { chromium, expect } from '@playwright/test'

let browser
before(async () => { browser = await chromium.launch({ channel: 'chrome' }) })
after(() => browser?.close())

// 单独编译官方控件，把编辑接口替换成发布包的公开入口，和第三方控件共用同一个实例。
function publicEntry() {
  const pkg = JSON.parse(readFileSync('.generated/vue/package.json', 'utf8'))
  const entry = resolve('.generated/vue', pkg.exports['.'].import)
  return {
    name: 'notakit-public-entry',
    enforce: 'pre',
    resolveId(id, importer) {
      if (id === pkg.name || (importer?.includes('/src/editor/') && resolve(dirname(importer), id) === resolve('src/editor/api'))) return entry
      if (id === pkg.name + '/style.css') return resolve('.generated/vue', pkg.exports['./style.css'].default)
    },
  }
}

// 直接消费打包后的 JS、CSS、WASM 和字体。所有请求在进程内响应。
async function open(t, name, ready = '.nk-view .screen svg') {
  const { output } = await build({
    configFile: false, publicDir: false, logLevel: 'error', plugins: [vue(), publicEntry()],
    build: { write: false, rollupOptions: { input: 'tests/vue/' + name + '.js' } },
  })
  const entry = output.find(f => f.isEntry)
  const css = output.find(f => f.fileName.endsWith('.css'))
  const html = '<link rel="stylesheet" href="/' + css.fileName + '"><div id="app"></div>' +
    '<script type="module" src="/' + entry.fileName + '"></script>'
  const page = await browser.newPage({ viewport: { width: 1100, height: 1450 } })
  const errors = []
  page.on('pageerror', error => errors.push(error.message))
  page.on('console', msg => { if (msg.type() === 'error') errors.push(msg.text()) })
  t.after(async () => {
    await page.close()
    assert.deepEqual(errors, [])
  })
  let wasm = 0
  await page.route('**/*', route => {
    const path = new URL(route.request().url()).pathname.slice(1)
    if (!path) return route.fulfill({ contentType: 'text/html', body: html })
    const file = output.find(f => f.fileName === path)
    if (!file) return route.abort()
    if (path.endsWith('.wasm')) wasm++
    const mime = { js: 'text/javascript', css: 'text/css', wasm: 'application/wasm' }
    return route.fulfill({ contentType: mime[path.split('.').at(-1)] ?? 'application/octet-stream',
      body: file.code ?? Buffer.from(file.source) })
  })
  await page.goto('http://localhost/')
  await expect(page.locator(ready).first()).toBeVisible()
  assert.equal(wasm, 1)
  return { page, entry }
}

test('展示入口独立打包，50 张谱共用引擎，单题更新只重排该题', async t => {
  const { page, entry } = await open(t, 'sheet')
  assert.ok(!Object.keys(entry.modules).some(path => path.endsWith('/.generated/vue/index.js')))
  await expect(page.locator('.nk-view .screen svg')).toHaveCount(50)
  await expect(page.locator('[role=application], [data-note], .caret, .beat-issue')).toHaveCount(0)
  await page.evaluate(() => { sheet.first.value = 'E4' })
  await expect.poll(() => page.evaluate(() => sheet.layouts)).toBe(51)
})

const staff = '#target .screen rect[data-layer=staff]'
const decorations = ':is([data-note], .caret, .selected, .beat-issue, .beat-delta, .signature)'
const source = page => page.evaluate(() => fixture.a.getSource())
const button = (where, name) => where.getByRole('button', { name, exact: true })

test('独立工具栏、键盘和多个视图共享选区和历史，切换实例或卸载时互不干扰', async t => {
  const { page } = await open(t, 'composition')
  const toolbar = page.locator('header')
  const keyboard = page.locator('footer')
  const original = await source(page)
  const mirror = page.locator('#mirror .screen')
  const initial = await mirror.innerHTML()
  const mirrorSvg = await mirror.locator('svg').elementHandle()
  await page.locator(staff).first().click()
  assert.ok(await mirrorSvg.evaluate(svg => svg.isConnected))
  await expect(page.locator('#second rect.selected')).toHaveCount(2)
  await button(toolbar, '八分音符').click()
  await expect(button(keyboard, '八分音符')).toHaveAttribute('aria-pressed', 'true')
  await button(keyboard, 'F4').click()
  await expect(page.locator('#target')).toBeFocused()
  assert.match(await source(page), /F4/)
  assert.notEqual(await mirror.innerHTML(), initial)
  await expect(mirror.locator(decorations)).toHaveCount(0)
  await button(toolbar, '撤销').click()
  await button(toolbar, '撤销').click()
  assert.equal(await source(page), original)
  await button(toolbar, '重做').click()
  await expect(button(keyboard, '八分音符')).toHaveAttribute('aria-pressed', 'true')
  await page.evaluate(() => { fixture.ui.other = true })
  await expect(page.locator(staff)).toHaveCount(1)
  await expect(button(toolbar, '撤销')).toBeDisabled()
  await page.locator(staff).click()
  await button(keyboard, 'D4').click()
  assert.match(await page.evaluate(() => fixture.b.getSource()), /D4/)
  await page.evaluate(() => { fixture.ui.show = false })
  await expect(page.locator('#target')).toHaveCount(0)
  await page.evaluate(() => fixture.a.undo())
  assert.equal(await source(page), original)
  await page.evaluate(() => fixture.a.setMode('symbols'))
  await expect(page.locator('#second.symbol-strip')).toHaveCount(1)
  await page.evaluate(() => fixture.a.load('!symbol(ff)'))
  await expect(page.locator('#mirror svg')).toHaveCount(1)
  await expect(mirror.locator(decorations)).toHaveCount(0)
  await page.evaluate(() => fixture.unmount())
  assert.equal(await page.evaluate(() => fixture.a.ready || fixture.b.ready), false)
})

test('真实拖动只预览当前视图，打印和导出保持原谱，切换只读取消，松手只提交一次', async t => {
  const { page } = await open(t, 'composition')
  const original = await source(page)
  const snapshot = () => page.evaluate(async () => {
    const svg = await fixture.view.value.exportSvg()
    return [svg, ...['#target .print', '#second .print', '#mirror .screen'].map(s => document.querySelector(s).innerHTML)]
  })
  const frame = () => page.locator('#target .screen svg').evaluate(svg => {
    const box = svg.getBoundingClientRect()
    const top = svg.querySelector('line[stroke-width="1"]').getBoundingClientRect().top
    return [box.width, box.height, top]
  })
  const preview = page.locator('#target .screen .pitch-preview')
  const start = await frame()
  const before = await snapshot()
  const drag = async () => {
    const note = page.locator(staff).first()
    const originalNote = await note.elementHandle()
    const box = await note.boundingBox()
    const x = box.x + box.width / 2
    const y = box.y + box.height / 2
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x, y - 85, { steps: 9 })
    await expect(preview).toBeVisible()
    await expect(page.locator('#second .pitch-preview:visible, #mirror .pitch-preview:visible')).toHaveCount(0)
    assert.deepEqual(await originalNote.boundingBox(), box)
  }
  await drag()
  const moved = await frame()
  assert.ok(moved.every((value, i) => Math.abs(value - start[i]) < 0.1))
  assert.equal(await source(page), original)
  assert.ok((await snapshot()).every((item, i) => item === before[i]))
  await page.evaluate(() => { fixture.ui.detached = true })
  await page.mouse.up()
  await expect(preview).toBeHidden()
  await expect(page.locator('#target .screen svg')).toHaveCount(1)
  await expect(page.locator('#target .paper svg')).toHaveCount(0)
  assert.ok(await page.evaluate(async svg => (await fixture.view.value.exportSvg()) === svg, before[0]))
  await expect(page.locator('#target').locator(decorations)).toHaveCount(0)
  await page.locator('#target').dispatchEvent('keydown', { key: 'Delete' })
  assert.equal(await source(page), original)
  await page.evaluate(() => { fixture.ui.detached = false })
  await drag()
  await page.evaluate(() => { fixture.ui.locked = true })
  await page.mouse.up()
  await expect(preview).toBeHidden()
  await expect(page.locator('#target').locator(decorations)).toHaveCount(0)
  assert.equal(await source(page), original)
  await page.evaluate(() => { fixture.ui.locked = false })
  await drag()
  await page.mouse.up()
  await expect(preview).toBeHidden()
  assert.notEqual(await source(page), original)
  assert.equal(await page.evaluate(() => fixture.changes.length), 1)
  await page.evaluate(() => fixture.a.undo())
  assert.equal(await source(page), original)
  await expect(page.locator('#target .print').locator(decorations)).toHaveCount(0)
})

test('editor 可从 null 接入和解绑，独立谱源只在解绑时生效，readonly 始终优先', async t => {
  const { page } = await open(t, 'composition')
  const target = page.locator('#target')
  const change = patch => page.evaluate(data => { Object.assign(fixture.ui, data) }, patch)
  const svg = target.locator('.screen svg')
  const original = await source(page)
  await change({ show: false })
  await change({ show: true, detached: true })
  await expect(target).toBeAttached()
  await expect(target.locator('svg, [role=status], [role=alert]')).toHaveCount(0)
  await change({ source: '!symbol(presto)' })
  await expect(svg).toContainText('Presto')
  await change({ detached: false })
  await expect(page.locator(staff)).toHaveCount(3)
  const active = await svg.elementHandle()
  await change({ source: { view: 'Staff', print: { hide: [] }, body: { Symbols: [{ id: 1, args: ['allegro'] }] } } })
  assert.ok(await active.evaluate(node => node.isConnected))
  await page.locator(staff).first().click()
  await button(page.locator('footer'), 'F4').click()
  assert.match(await source(page), /F4/)
  await change({ detached: true })
  await expect(svg).toContainText('Allegro')
  await expect(target.locator(decorations)).toHaveCount(0)
  await change({ detached: false, locked: true })
  await expect(svg).not.toContainText('Allegro')
  await expect(target.locator(decorations)).toHaveCount(0)
  await change({ locked: false })
  await expect(page.locator(staff)).toHaveCount(3)
  await page.evaluate(() => fixture.a.undo())
  assert.equal(await source(page), original)
})

test('谱头回写谱码，宿主可临时隐藏而不改谱', async t => {
  const { page } = await open(t, 'source-model')
  const change = patch => page.evaluate(p => Object.assign(fixture.ui, p), patch)
  await change({ editing: true })
  await expect(page.locator(staff)).toHaveCount(3)
  await page.evaluate(() => fixture.editor.setHeader({ title: '茉莉花 "选段"', composer: '甲' }))
  const source = await page.evaluate(() => fixture.ui.source)
  assert.equal(source, '[nota title="茉莉花 \\"选段\\"",composer="甲"] C4 D4 E4')
  const screen = page.locator('#target .screen')
  await expect(screen).toContainText('茉莉花')
  await change({ viewOptions: { showHeader: false } })
  await expect(screen).not.toContainText('茉莉花')
  await change({ editing: false })
  await expect(page.locator('#target.nk-view')).toBeVisible()
  await expect(screen).not.toContainText('茉莉花')
  await change({ viewOptions: { showHeader: true } })
  await expect(screen).toContainText('作曲：甲')
  assert.equal(await page.evaluate(() => fixture.ui.source), source)
})

test('v-model:source 同步谱码，编辑、解绑、撤销、重做和外部修正保持一致', async t => {
  const { page } = await open(t, 'source-model')
  const state = () => page.evaluate(() => ({ ...fixture.ui }))
  const change = patch => page.evaluate(p => Object.assign(fixture.ui, p), patch)
  await change({ editing: true })
  await expect(page.locator(staff)).toHaveCount(3)
  await page.locator(staff).first().click()
  assert.equal((await state()).updates, 0)
  await button(page.locator('footer'), 'F4').click()
  const edited = await state()
  assert.equal(edited.source, 'F4 D4 E4')
  assert.equal(edited.updates, 1)
  const committed = await page.locator('#target .print').innerHTML()
  await change({ editing: false })
  await expect(page.locator('#target.nk-view')).toHaveCount(1)
  assert.equal(await page.locator('#target .screen').innerHTML(), committed)
  await change({ editing: true })
  await button(page.locator('header'), '撤销').click()
  assert.equal((await state()).source, 'C4 D4 E4')
  await button(page.locator('header'), '重做').click()
  assert.equal((await state()).source, edited.source)
  await change({ source: 'C4\nR2' })
  await expect.poll(async () => (await state()).errors).toBe(1)
  assert.equal(await page.evaluate(() => fixture.editor.getSource()), edited.source)
  await change({ source: 'A4 B4' })
  await expect(page.locator(staff)).toHaveCount(2)
  assert.equal((await state()).updates, 3)
})

test('手动释放编辑器会停止待处理的文档、视图和面板同步，可重复释放', async t => {
  const { page } = await open(t, 'source-model')
  await page.evaluate(() => { fixture.ui.editing = true })
  await expect(page.locator(staff)).toHaveCount(3)
  await page.evaluate(() => {
    const { editor, ui } = fixture
    ui.changes = 0
    editor.onDocumentChange(() => ui.changes++)
    editor.load('F4')
    ui.panelLayout = { position: { x: 50, y: 60 } }
    ui.source = 'E4'
    editor.dispose()
    editor.dispose()
  })
  await expect(page.locator(staff)).toHaveCount(0)
  const state = await page.evaluate(() => {
    const { editor, ui } = fixture
    return [editor.ready, editor.panelLayout, ui.changes, ui.errors]
  })
  assert.deepEqual(state, [false, {}, 0, 0])
  await assert.rejects(page.evaluate(() => fixture.editor.onDocumentChange(() => {})), /编辑器已释放/)
})

test('v-model:source 回写独立的 NotaScore 快照，保留谱名、ID 与撤销历史', async t => {
  const { page } = await open(t, 'source-model')
  await page.evaluate(() => { fixture.ui.editing = true })
  await expect(page.locator(staff)).toHaveCount(3)
  const initial = await page.evaluate(() => {
    const score = fixture.editor.getScore()
    score.title = '结构化乐谱'
    fixture.original = score
    fixture.ui.source = score
    return score
  })
  await expect.poll(() => page.evaluate(() => fixture.editor.getScore().title)).toBe(initial.title)
  await page.locator(staff).first().click()
  await button(page.locator('footer'), 'G4').click()
  const edited = await page.evaluate(() => fixture.ui.source)
  assert.equal(typeof edited, 'object')
  assert.equal(edited.title, initial.title)
  assert.notDeepEqual(edited, initial)
  assert.deepEqual(await page.evaluate(() => fixture.original), initial)
  assert.deepEqual(edited, await page.evaluate(() => fixture.editor.getScore()))
  await page.evaluate(() => {
    fixture.ui.source = Object.fromEntries(Object.entries(fixture.ui.source).reverse())
    fixture.ui.editing = false
  })
  await expect(page.locator('#target.nk-view .screen svg')).toBeVisible()
  await page.evaluate(() => { fixture.ui.editing = true })
  await page.evaluate(() => {
    fixture.editor.undo()
    fixture.ui.editing = false
  })
  assert.deepEqual(await page.evaluate(() => fixture.ui.source), initial)
  assert.equal(await page.evaluate(() => fixture.ui.updates), 2)
  await page.evaluate(() => { fixture.ui.editing = true })
  await expect(page.locator(staff)).toHaveCount(3)
  await page.evaluate(() => { fixture.ui.source.title = '外部修改' })
  await expect.poll(() => page.evaluate(() => fixture.editor.getScore().title)).toBe('外部修改')
})

test('官方组件和自定义按钮通过发布包共享选区、输入、面板请求与撤销历史', async t => {
  const { page, entry } = await open(t, 'headless')
  const sources = Object.keys(entry.modules).filter(path => path.includes('/src/'))
  assert.ok(sources.some(path => path.includes('/editor/controls/Controls.vue')))
  assert.deepEqual(sources.filter(path => /\/src\/(?:core|engine|notation)\/|\/editor\/(?:useNotaEditor|commands\/commands|view\/viewHost)\.ts/.test(path)), [])
  const tools = page.locator('header')
  const keyboard = page.locator('footer')
  const script = () => page.locator('pre').textContent()
  const initial = await script()
  await page.locator(staff).first().click()
  await expect(page.locator('#custom-state')).toHaveText('0 · quarter')
  await button(page, '自定义八分').click()
  await expect(button(tools, '八分音符')).toHaveAttribute('aria-pressed', 'true')
  await expect(button(keyboard, '八分音符')).toHaveAttribute('aria-pressed', 'true')
  await button(page, '自定义 G4').click()
  await expect(page.locator('pre')).toContainText('G4/8')
  await button(tools, '撤销').click()
  await expect(page.locator('pre')).toContainText('C4/8')
  await button(page, '自定义撤销').click()
  assert.equal(await script(), initial)
  await button(tools, '重做').click()
  await expect(page.locator('#custom-state')).toHaveText('0 · eighth')
  await button(tools, '力度').click()
  await expect(page.locator('aside')).toBeVisible()
  await expect(page.locator('.nk-floating-panel')).toHaveCount(0)
  await button(page.locator('aside'), 'sfz').click()
  await expect(page.locator('pre')).toContainText('!sfz')
  await button(page, '更改曲中拍号').first().click()
  await button(page, '自定义变拍').click()
  await expect(page.locator('pre')).toContainText('!toTime(6/8)')
  await expect(page.locator('pre')).toHaveText(/^\[nota time=4\/4\]/)
  await button(page, '自定义撤销').click()
  await expect(page.locator('pre')).toContainText('!toTime(3/4)')
  await page.locator(staff).first().click()
  await page.keyboard.press('n')
  await button(page, '自定义 G4').click()
  await expect(page.locator('pre')).toContainText('C4/8 G4/8')
  await button(tools, '撤销').click()
  await expect(page.locator('pre')).not.toContainText('G4/8')
})

test('共享面板按来源使用工具栏浮窗或软键盘内嵌布局，设置使用模态框', async t => {
  const { page } = await open(t, 'composition')
  const toolbar = page.locator('header')
  const keyboard = page.locator('footer')
  await page.locator(staff).first().click()
  await button(toolbar, '奏法与装饰').click()
  await expect(button(page, '顿音')).toBeVisible()
  await button(keyboard, '力度').click()
  await expect(button(page, 'sfz')).toBeVisible()
  await expect(button(page, '顿音')).toHaveCount(0)
  await button(page, 'sfz').click()
  assert.match(await source(page), /!sfz/)
  await button(toolbar, '谱面设置').click()
  await expect(page.getByRole('dialog')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  await button(keyboard, '力度').click()
  await expect(button(keyboard, '固定面板')).toBeVisible()
  await expect(button(page, '拖动面板')).toHaveCount(0)
  await button(keyboard, '返回录入').click()
  await page.setViewportSize({ width: 390, height: 844 })
  await button(toolbar, '力度').click()
  await expect(button(page, '拖动面板')).toBeVisible()
  await expect(button(page, 'sfz')).toHaveAttribute('aria-pressed', 'true')
  await page.evaluate(() => { fixture.ui.other = true })
  await expect(button(page, 'sfz')).toHaveCount(0)
})

test('无谱面和官方控件也能读选区、批量编辑并一次撤销', async t => {
  const { page } = await open(t, 'bare', 'output')
  const output = page.locator('output')
  assert.ok(await page.evaluate(() => bare.readonly()))
  await page.evaluate(() => { bare.editor.selectNotes([0, 2]) })
  await expect(output).toHaveText('2 · C4 D4 E4')
  await page.evaluate(() => { bare.editor.setDynamic('mf') })
  await expect(output).toHaveText(/!mf C4 D4 !mf E4/)
  await page.evaluate(() => bare.editor.undo())
  await expect(output).toHaveText(/ · C4 D4 E4$/)
  assert.ok(await page.evaluate(() => !bare.editor.canUndo && bare.editor.canRedo))
  await page.evaluate(() => {
    bare.editor.select(1)
    bare.editor.setChordMode(true)
    bare.editor.writePitch({ step: 'F', octave: 4 })
  })
  assert.deepEqual(await page.evaluate(() => bare.editor.state.note.pitches.map(p => p.step)), ['D', 'F'])
})

test('原生模态框内可以固定浮动面板，退出面板保留外层编辑器', async t => {
  const { page } = await open(t, 'composition')
  await page.evaluate(() => {
    const dialog = document.body.appendChild(document.createElement('dialog'))
    dialog.append(document.getElementById('app'))
    dialog.showModal()
  })
  await button(page.locator('header'), '力度').click()
  const pin = button(page, '固定面板')
  await pin.click({ timeout: 3000 })
  await expect(pin).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.press('Escape')
  await expect(pin).toHaveCount(0)
  await expect(page.getByRole('dialog')).toBeVisible()
})

test('复制符号浮窗自动固定两窗，分类独立，重开沿用最后手动调整的布局', async t => {
  const { page } = await open(t, 'composition')
  await page.locator(staff).first().click()
  const trigger = button(page.locator('header'), '力度')
  await trigger.click()
  const windows = page.locator('.nk-floating-panel')
  const first = windows.first()
  const second = windows.nth(1)
  await button(first, '常用').click()
  await button(first, '复制窗口').click()
  await expect(windows).toHaveCount(2)
  for (const panel of [first, second]) {
    await expect(button(panel, '固定面板')).toHaveAttribute('aria-pressed', 'true')
    await expect(button(panel, '常用')).toHaveAttribute('aria-pressed', 'true')
  }
  await button(second, '力度').click()
  await button(second, 'sfz').click()
  assert.match(await source(page), /!sfz/)
  await expect(button(first, '常用')).toHaveAttribute('aria-pressed', 'true')
  const initial = await first.boundingBox()
  await button(second, '拖动面板').press('Shift+ArrowDown')
  await button(second, '调整面板大小').press('Shift+ArrowLeft')
  const moved = await second.boundingBox()
  assert.ok(moved.width < initial.width)
  assert.deepEqual(await first.boundingBox(), initial)
  await button(second, '返回录入').click()
  await button(first, '返回录入').click()
  await trigger.click()
  await expect(windows).toHaveCount(1)
  await expect.poll(() => first.boundingBox()).toEqual(moved)
  const grip = await button(first, '拖动面板').boundingBox()
  await page.mouse.move(grip.x + 12, grip.y + 12)
  await page.mouse.down()
  await page.mouse.move(grip.x + 12, page.viewportSize().height - 4, { steps: 5 })
  await page.mouse.up()
  const bottom = await first.boundingBox()
  await button(first, '复制窗口').click()
  const nearby = await second.boundingBox()
  assert.ok(nearby.y < bottom.y && bottom.y - nearby.y < 60)
  assert.ok(Math.abs(nearby.x - bottom.x) < 60)
})

test('符号浮窗可拖动调整大小，重新打开保留尺寸，双击恢复', async t => {
  const { page } = await open(t, 'composition')
  const openMarks = () => button(page.locator('header'), '力度').click()
  await openMarks()
  const handle = button(page, '调整面板大小')
  const area = page.getByRole('region', { name: '操作栏' })
  const original = await area.boundingBox()
  const grip = await handle.boundingBox()
  await page.mouse.move(grip.x + 10, grip.y + 10)
  await page.mouse.down()
  await page.mouse.move(grip.x - 290, grip.y + 90, { steps: 5 })
  await page.mouse.up()
  const resized = await area.boundingBox()
  assert.ok(resized.width < original.width - 250 && resized.height > original.height)
  await button(page, '返回录入').click()
  await openMarks()
  await expect(handle).toBeVisible()
  assert.equal((await area.boundingBox()).width, resized.width)
  await handle.dblclick()
  await expect.poll(async () => (await area.boundingBox()).width).toBe(original.width)
})

test('分页拖音后每页打印与完整排版一致，后页可继续改音，撤销和重做同步导出', async t => {
  const { page } = await open(t, 'composition')
  await page.addStyleTag({ content: '#target .nk-canvas { max-height: 360px; overflow: auto }' })
  await page.evaluate(() => fixture.a.load('[nota paper=A4,time=4/4] C4/1 | !lineBreak D4/1 | !lineBreak B4/1' +
    ' | !pageBreak !lyric("春") E4/1 | !pageBreak G4/1'))
  const printed = page.locator('#target .print svg')
  await expect(printed).toHaveCount(3)
  const snapshot = async () => {
    // 同一会话中的只读视图每次完整排版，作为分页命中更新的对照。
    const result = await page.evaluate(async () => {
      const pages = selector => Array.from(document.querySelectorAll(selector), el => el.outerHTML)
      const fresh = pages('#mirror .paper svg')
      const actual = pages('#target .print svg')
      return { matches: fresh.length === 3 && fresh.every((svg, i) => svg === actual[i]),
        source: fixture.a.getSource(), svg: await fixture.view.value.exportSvg(), last: await fixture.view.value.exportPageSvg(3) }
    })
    assert.ok(result.matches)
    return result
  }
  const drag = async index => {
    const target = page.locator(staff).nth(index)
    await target.scrollIntoViewIfNeeded()
    await expect(page.locator('#target .screen .staff-chord[data-note]').nth(index)).toBeVisible()
    const box = await target.boundingBox()
    const x = box.x + box.width / 2
    const y = box.y + box.height / 2
    await page.mouse.move(x, y)
    await page.mouse.down()
    await page.mouse.move(x, y - 30, { steps: 4 })
    await page.mouse.up()
  }
  const before = await snapshot()
  await drag(0)
  const first = await snapshot()
  assert.notEqual(first.svg, before.svg)
  assert.equal(first.last, before.last)
  // 首行改音后继续拖动同页末行，检查谱行移动后的命中坐标，再滚动到末页并返回。
  await drag(2)
  const third = await snapshot()
  assert.notEqual(third.svg, first.svg)
  assert.equal(third.last, first.last)
  await drag(4)
  const last = await snapshot()
  assert.notEqual(last.last, third.last)
  await page.evaluate(() => fixture.a.undo())
  assert.deepEqual(await snapshot(), third)
  await page.evaluate(() => fixture.a.redo())
  assert.deepEqual(await snapshot(), last)
  // 首尾两页反复变化后，中间页的歌词仍能在原来的音符上进入编辑。
  const lyric = page.locator('#target .screen [data-lyric]')
  await lyric.scrollIntoViewIfNeeded()
  await lyric.click()
  await expect(page.locator('#target .nk-inline-lyric')).toHaveValue('春')
  // 解绑后仍展示全部已提交的谱页。
  await page.evaluate(() => { fixture.ui.detached = true })
  await expect(page.locator('#target .screen .staff-chord')).toHaveCount(5)
  await expect(page.locator('#target .screen ' + decorations)).toHaveCount(0)
  assert.equal(await page.evaluate(() => fixture.view.value.exportSvg()), last.svg)
})

test('四种谱式缩短音符、补休止和撤销后复用同页其他谱行，打印与完整排版一致', async t => {
  const { page } = await open(t, 'composition')
  for (const mode of ['staff', 'mixed', 'jianpu', 'single']) {
    const note = mode === 'single' ? 'X' : 'C4'
    await page.evaluate(source => fixture.a.load(source),
      '[nota paper=A4,view=' + mode + ',time=4/4] ' + [note, note + '/1 | !lineBreak ' + note, note].join('/1 | !pageBreak ') + '/1')
    const printed = page.locator('#target .print svg')
    await expect(printed).toHaveCount(3)
    const before = await printed.evaluateAll(pages => {
      window.unchanged = [pages[0].firstElementChild, pages[2].firstElementChild]
      window.otherLine = pages[1].querySelectorAll('.staff-system, .system')[1]
      return pages[1].innerHTML
    })
    await page.evaluate(() => {
      fixture.a.select(1)
      fixture.a.setDuration('half', false)
    })
    const compare = () => page.evaluate(() => {
      const pages = document.querySelectorAll('#target .print svg')
      return {
        reused: window.otherLine?.isConnected && window.unchanged.every((node, i) => pages[i * 2].firstElementChild === node),
        matches: document.querySelector('#target .print').innerHTML === document.querySelector('#mirror .paper').innerHTML,
        middle: pages[1].innerHTML,
      }
    })
    const edited = await compare()
    assert.notEqual(edited.middle, before, mode)
    assert.deepEqual(edited, { reused: true, matches: true, middle: edited.middle }, mode)
    await page.evaluate(() => fixture.a.undo())
    assert.deepEqual(await compare(), { reused: true, matches: true, middle: before }, mode)
  }
})

test('简谱行首标点改变连谱号缩进时，各页均与完整排版一致', async t => {
  const { page } = await open(t, 'composition')
  const printed = page.locator('#target .print svg')
  for (const word of ['春', '（春', '春']) {
    const score = '[nota view=jianpu,paper=A4,time=4/4] !group(brace){' +
      '!staff(a,treble){!lyric("' + word + '") C5/1 | !pageBreak D5/1} ' +
      '!staff(b,treble){E4/1 | !pageBreak F4/1}}'
    await page.evaluate(source => fixture.a.load(source), score)
    await expect(printed).toHaveCount(2)
    await expect(printed.first()).toContainText(word)
    assert.ok(await page.evaluate(() => document.querySelector('#target .print').innerHTML ===
      document.querySelector('#mirror .paper').innerHTML))
  }
})

test('跨页圆滑线、换页和页内重新分行都与完整排版一致', async t => {
  const { page } = await open(t, 'composition')
  const compare = async (score, count) => {
    await page.evaluate(score => fixture.a.load(score), score)
    await expect(page.locator('#target .print svg')).toHaveCount(count)
    assert.ok(await page.evaluate(() => document.querySelector('#target .print').innerHTML ===
      document.querySelector('#mirror .paper').innerHTML))
  }
  const slur = '[nota paper=A4] !start(slur,a) C5/1 | !pageBreak D5/1 !end(a)'
  await compare(slur, 2)
  await compare(slur.replace('C5', 'G6'), 2)

  // 两条圆滑线共用第二行。反复跨页编辑，检查先前改过的谱行和被推移的相邻行。
  let linked = '[nota paper=A4] !start(slur,a) C5/1 | !lineBreak D5/2 !end(a) !start(slur,b) E5/2' +
    ' | !lineBreak F5/1 !end(b) | !lineBreak A4/1 | !pageBreak B4/1 | !lineBreak G4/1'
  await compare(linked, 2)
  for (const [before, after] of [['C5', 'C7'], ['B4', 'B6'], ['A4/1', 'A5/1'], ['F5', 'D4'], ['G4', 'G3']]) {
    linked = linked.replace(before, after)
    await compare(linked, 2)
  }
  const tight = '[nota paper=A5,margins=(10mm,10mm,84mm,10mm)] C5/1' + ' | !lineBreak G4/1'.repeat(13)
  await compare(tight, 2)
  await compare(tight.replace('C5', 'C8'), 3)
  await compare(tight, 2)

  // 第二页继承前页 G 大调和 6/8。添加临时降号挤出一行，页数没有变化。
  const bar = 'F#4/8 E4/8 D4/8 C4/8 D4/8 E4/8'
  const middle = '[nota time=4/4,paper=A5,margins=(10mm,29mm,10mm,10mm)] ' +
    'C4/1 | !toTime(6/8) !toKey(G) G4/2. | !pageBreak ' + Array(4).fill(bar).join(' | ') + ' | !pageBreak A4/2.'
  const lines = page.locator('#target .print svg').nth(1).locator('.staff-system')
  await compare(middle, 3)
  await compare(middle.replace('E4', 'A4'), 3)
  await expect(lines).toHaveCount(1)
  await compare(middle, 3)
  await compare(middle.replace('F#4', 'Fb4'), 3)
  await expect(lines).toHaveCount(2)
  await compare(middle, 3)
  await expect(lines).toHaveCount(1)
})

test('同一会话可同时按原稿分页和按试卷连续排版，修改音符后仍能恢复原分页', async t => {
  const { page } = await open(t, 'source-model')
  const change = patch => page.evaluate(p => Object.assign(fixture.ui, p), patch)
  const source = '[nota title="测试曲名",paper=A4,width=150mm] C4 | !pageBreak D4'
  await change({ source, editing: true, mirror: true, layoutOptions: { pagination: 'continuous', showHeader: false }, viewOptions: { columnWidthMm: 90 } })
  const printed = page.locator('#target .print svg')
  await expect(printed).toHaveCount(1)
  await expect(page.locator('#original .paper svg')).toHaveCount(2)
  await expect(page.locator('#original .paper')).toContainText('测试曲名')
  await expect(printed).not.toContainText('测试曲名')
  assert.ok(Math.abs(parseFloat(await printed.getAttribute('width')) * 25.4 / 72 - 90) < 1)
  await button(page, '谱面设置').click()
  await expect(button(page, '分页')).toHaveCount(0)
  await expect(button(page, '谱头')).toHaveCount(0)
  await expect(button(page, '整栏')).toBeVisible()
  await button(page, '返回录入').click()
  await page.locator(staff).first().click()
  await button(page.locator('footer'), 'F4').click()
  const edited = await page.evaluate(() => fixture.ui.source)
  assert.match(edited, /paper=A4/)
  assert.match(edited, /width=150mm/)
  assert.match(edited, /F4.*!pageBreak/)
  await page.evaluate(() => fixture.editor.undo())
  assert.equal(await page.evaluate(() => fixture.ui.source), source)
  await change({ layoutOptions: undefined, viewOptions: undefined })
  await expect(printed).toHaveCount(2)
})

test('共享会话的试听、拖音、播放光标和导出互相独立', async t => {
  const { page } = await open(t, 'playback')
  const heard = () => page.evaluate(() => fixture.heard)
  const original = await page.evaluate(() => fixture.view.value.exportSvg())
  const notes = page.locator(staff)
  await notes.nth(2).click()
  await notes.nth(3).click()
  assert.deepEqual(await heard(), [])
  await notes.first().click()
  await page.evaluate(() => { fixture.cursor.value = fixture.editor.getPlaybackTimeline().anchors[1] })
  await expect(page.locator('.nk-playhead')).toHaveCount(2)
  assert.equal(await page.evaluate(() => fixture.editor.state.selected), 0)
  assert.equal(await page.evaluate(() => fixture.editor.canUndo), false)
  assert.equal(await page.evaluate(() => fixture.view.value.exportSvg()), original)
  await button(page,'E4').click()
  assert.deepEqual(await heard(), [[60], [64]])
  await page.evaluate(() => { fixture.editor.undo(); fixture.editor.redo() })
  assert.deepEqual(await heard(), [[60], [64]])
  const box = await notes.first().boundingBox()
  const x = box.x + box.width / 2, y = box.y + box.height / 2
  await page.mouse.move(x, y)
  await page.mouse.down()
  await page.mouse.move(x, y - 36, { steps: 25 })
  await page.mouse.move(x + 6, y - 36, { steps: 5 })
  await page.mouse.up()
  const drag = (await heard()).slice(2).flat()
  assert.ok(drag.length >= 2)
  assert.deepEqual(drag, [...new Set(drag)].sort((a,b) => a-b))
  await page.evaluate(() => fixture.editor.undo())
  assert.equal(await page.evaluate(() => fixture.editor.state.note.pitches[0].step), 'E')
  await notes.last().click()
  assert.deepEqual((await heard()).at(-1), [67,72])
})
