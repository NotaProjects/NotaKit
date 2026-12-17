import { test, expect, type Page } from '@playwright/test'
import { writeFileSync } from 'node:fs'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
async function openEditor(page: Page) {
  await page.goto('/playground/#view')
  await button(page, 'NotaEditor').click()
}

declare global {
  interface Window {
    pcm: number[]
    sampleRate: number
    audioContexts: number
    playerContext: AudioContext
  }
}

// 在实际送往 destination 的总线上分接一条录音支路。保留真实 AudioContext、MP3 解码和 Web Audio 时钟。
async function capture(page: Page) {
  await page.addInitScript(() => {
    window.pcm = []
    window.audioContexts = 0
    const connect = AudioNode.prototype.connect
    window.AudioContext = new Proxy(AudioContext, {
      construct(Ctor, args) {
        window.audioContexts++
        const ctx = new Ctor(...args)
        window.playerContext = ctx
        const recorder = ctx.createScriptProcessor(1024, 1, 1)
        window.sampleRate = ctx.sampleRate
        recorder.onaudioprocess = e => {
          for (const value of e.inputBuffer.getChannelData(0)) window.pcm.push(value)
        }
        recorder.connect(ctx.destination)
        AudioNode.prototype.connect = function(this: AudioNode, dest: AudioNode | AudioParam, ...args: number[]) {
          if (dest === ctx.destination) Reflect.apply(connect, this, [recorder])
          return Reflect.apply(connect, this, [dest, ...args])
        } as typeof connect
        return ctx
      },
    })
  })
}
async function rms(page: Page, ms = 120) {
  return page.evaluate(ms => {
    const data = window.pcm.slice(-Math.round(window.sampleRate * ms / 1000))
    return Math.sqrt(data.reduce((sum,x) => sum + x*x, 0) / data.length)
  }, ms)
}
async function audible(page: Page) {
  await expect.poll(() => rms(page), { intervals: [35, 50, 60] }).toBeGreaterThan(0.001)
}
async function silence(page: Page) {
  await page.waitForTimeout(320)
  expect(await rms(page)).toBeLessThan(0.00001)
}
async function save(page: Page, path: string) {
  const { pcm, rate } = await page.evaluate(() => ({ pcm: window.pcm.map(v => Math.round(Math.max(-1,Math.min(1,v))*32767)), rate: window.sampleRate }))
  const wav = Buffer.alloc(44 + pcm.length * 2)
  wav.write('RIFF')
  wav.writeUInt32LE(wav.length - 8, 4)
  wav.write('WAVEfmt ', 8)
  wav.writeUInt32LE(16, 16)
  wav.writeUInt16LE(1, 20)
  wav.writeUInt16LE(1, 22)
  wav.writeUInt32LE(rate, 24)
  wav.writeUInt32LE(rate * 2, 28)
  wav.writeUInt16LE(2, 32)
  wav.writeUInt16LE(16, 34)
  wav.write('data', 36)
  wav.writeUInt32LE(pcm.length * 2, 40)
  pcm.forEach((v, i) => wav.writeInt16LE(v, 44 + i * 2))
  writeFileSync(path, wav)
}

test('首页点击播放才加载钢琴，切换谱式后可暂停并继续', async ({ page }) => {
  await capture(page)
  const samples: string[] = []
  page.on('request', r => { if (/FluidR3.*\.txt$/.test(r.url())) samples.push(r.url()) })
  await page.goto('/')
  const hero = page.getByRole('figure', { name: /茉莉花/ })
  await expect(hero.getByRole('button', { name: '播放' })).toBeEnabled()
  expect(await page.evaluate(() => window.audioContexts)).toBe(0)
  expect(samples).toHaveLength(0)
  await button(page, '播放').click()
  await audible(page)
  await button(page, '简五对照').click()
  await expect(hero.locator('.nk-playhead').first()).toBeVisible()
  await button(page, '暂停').click()
  await silence(page)
  await button(page, '继续').click()
  await audible(page)
  expect(samples).toHaveLength(1)
  expect(await page.evaluate(() => window.audioContexts)).toBe(1)
})

test('默认静音，试听和播放共享真实钢琴，暂停、定位、循环和停止可撤销发声', async ({ page }, testInfo) => {
  await capture(page)
  const assets: string[] = []
  page.on('request', r => { if (/FluidR3|PlaybackDemo/.test(r.url())) assets.push(r.url()) })
  await openEditor(page)
  const staff = page.locator('.screen rect[data-layer=staff]')
  await staff.first().click()
  expect(assets).toHaveLength(0)
  expect(await page.evaluate(() => window.audioContexts)).toBe(0)
  await button(page, '播放与试听').click()
  await expect(button(page, '播放')).toBeEnabled()
  expect(assets.filter(s => /FluidR3[^/]*\.txt$/.test(s))).toHaveLength(0)
  await page.getByLabel('录入试听').check()
  await expect(page.getByText('试听已就绪')).toBeVisible()
  await staff.nth(2).click()
  await audible(page)
  await page.waitForTimeout(500)
  await silence(page)
  await page.keyboard.press('ArrowUp')
  await audible(page)
  await button(page, '撤销').click()
  await expect(button(page, '重做')).toBeEnabled()
  await button(page, '从选中处播放').click()
  await audible(page)
  await expect(page.locator('.nk-playhead')).toBeVisible()
  const drawing = await page.locator('.screen svg').elementHandle()
  await page.waitForTimeout(830)
  expect(await drawing!.evaluate(n => n.isConnected)).toBe(true)
  await expect(button(page, '重做')).toBeEnabled()
  await button(page, '暂停').click()
  await silence(page)
  const progress = page.getByLabel('播放位置')
  await progress.press('Home')
  await silence(page)
  await button(page, '继续').click()
  await audible(page)
  await page.waitForTimeout(480)
  await page.getByRole('button', { name: /^终点 / }).click()
  await button(page, '选段循环').click()
  await page.waitForTimeout(1150)
  await audible(page)
  await button(page, '停止').click()
  await silence(page)
  await expect(page.locator('.nk-playhead')).toHaveCount(0)
  await button(page, '播放').click()
  await audible(page)
  await staff.nth(1).click()
  await page.keyboard.press('ArrowUp')
  await silence(page)
  await expect(button(page,'播放')).toBeVisible()
  expect(assets.filter(s => /FluidR3[^/]*\.txt$/.test(s))).toHaveLength(1)
  expect(await page.evaluate(() => window.audioContexts)).toBe(1)
  const path = testInfo.outputPath('playback.wav')
  await save(page, path)
  await testInfo.attach('试听与整曲录音', { path, contentType: 'audio/wav' })
})

test('只读光标跟随反复遍次，在各谱式下独立于 SVG 与打印', async ({ page }) => {
  await page.goto('/playground/#view')
  await page.getByRole('textbox', { name: 'NotaScript' }).fill('[nota time=1/4] |: !tempo(120) C4 :| D4')
  await button(page, '播放与试听').click()
  const bar = page.locator('.nk-view .nk-playhead')
  for (const mode of ['jianpu', 'mixed', 'single', 'staff']) {
    await page.getByLabel('预览谱式').selectOption(mode)
    await button(page, '停止').click()
    await page.getByLabel('播放位置').evaluate(input => {
      ;(input as HTMLInputElement).value = '0.6'
      input.dispatchEvent(new Event('input', { bubbles: true }))
    })
    await expect(bar).toBeVisible()
    await expect(bar).toHaveAttribute('data-occurrence', '2')
    await expect(page.locator('svg .nk-playhead')).toHaveCount(0)
  }
  await page.emulateMedia({ media:'print' })
  await expect(bar).toBeHidden()
})

test('加载时停止能取消起播，混音和节拍器在长音中即时生效', async ({ page }) => {
  await capture(page)
  let resume!: () => void
  const gate = new Promise<void>(resolve => { resume = resolve })
  await page.route('**/*FluidR3*.txt', async route => { await gate; await route.continue() })
  await page.goto('/playground/#view')
  await page.getByRole('textbox', { name: 'NotaScript' }).fill('[nota time=4/4] !voice(a){!tempo(30) C4/1} !voice(b){E4/1}')
  await button(page, '播放与试听').click()
  await button(page, '播放').click()
  await expect(page.getByText('正在加载音色…')).toBeVisible()
  await button(page, '停止').click()
  resume()
  await silence(page)
  await button(page, '播放').click()
  await audible(page)
  await page.getByText('声部混音').click()
  await page.getByLabel('独奏').first().check()
  await page.getByLabel('静音').first().check()
  await silence(page)
  await page.getByLabel('独奏').first().uncheck()
  await audible(page)
  await page.getByLabel('播放位置').evaluate(input => {
    const range = input as HTMLInputElement
    range.value = '5.7'
    range.dispatchEvent(new Event('input', { bubbles: true }))
  })
  await page.waitForTimeout(160)
  await audible(page)
  await page.getByLabel('静音').last().check()
  await silence(page)
  await page.getByLabel('节拍器').check()
  await page.getByLabel('播放位置').press('Home')
  await audible(page)
  await button(page, '停止').click()
  await silence(page)
})

test('光标能随只读谱跨页滚动，定位时不替换谱面', async ({ page }) => {
  await page.goto('/playground/#view')
  await page.getByRole('textbox', { name: 'NotaScript' }).fill('[nota paper=A4,time=1/4] !tempo(60) C4 | !pageBreak D4')
  await button(page, '播放与试听').click()
  const svg = page.locator('.nk-view .screen > svg')
  await expect(page.locator('.nk-view .paper > svg')).toHaveCount(2)
  const el = await svg.elementHandle()
  const lines = page.locator('.nk-view .nk-playhead')
  await page.getByLabel('播放位置').press('End')
  await expect(lines).toHaveAttribute('data-bar','2')
  await expect(lines).toBeInViewport()
  expect(await el!.evaluate(n => n.isConnected)).toBe(true)
})

test('首次音色迟到时丢弃过期试听，随后软键盘和实体键盘仍能录入发声', async ({ page }) => {
  await capture(page)
  let release!: () => void
  const gate = new Promise<void>(resolve => { release = resolve })
  await page.route('**/*FluidR3*.txt', async route => { await gate; await route.continue() })
  await page.setViewportSize({ width: 640, height: 900 })
  await openEditor(page)
  await button(page, '播放与试听').click()
  await page.getByLabel('录入试听').check()
  const notes = page.locator('.screen rect[data-layer=staff]')
  await notes.first().click()
  const before = await notes.count()
  await page.keyboard.press('n')
  await page.keyboard.type('def')
  await page.waitForTimeout(600)
  release()
  await expect(page.getByText('试听已就绪')).toBeVisible()
  await silence(page)
  const peak = await page.evaluate(() => window.pcm.reduce((max, v) => Math.max(max, Math.abs(v)), 0))
  expect(peak).toBe(0)
  await button(page, 'G4').click()
  await audible(page)
  await page.waitForTimeout(500)
  await page.keyboard.press('a')
  await audible(page)
  await expect(notes).toHaveCount(before + 5)
})

test('播放中换谱撤销预排的长音，卸载关闭上下文，重新打开没有残留光标', async ({ page }) => {
  await capture(page)
  await page.goto('/playground/#view')
  const source = page.getByRole('textbox', { name: 'NotaScript' })
  await source.fill('[nota time=4/4] !tempo(60) C4/1 | D4/1')
  const toggle = button(page, '播放与试听')
  await toggle.click()
  await button(page, '播放').click()
  await audible(page)
  await source.fill('[nota time=2/4] !tempo(60) G4/2')
  await expect(page.getByLabel('播放位置')).toHaveAttribute('max', '2')
  await silence(page)
  await button(page, '播放').click()
  await audible(page)
  await toggle.click()
  await expect.poll(() => page.evaluate(() => window.playerContext.state)).toBe('closed')
  await toggle.click()
  await expect(button(page, '播放')).toBeEnabled()
  await expect(page.locator('.nk-playhead')).toHaveCount(0)
  expect(await page.evaluate(() => window.audioContexts)).toBe(1)
})

test('旋律补写的第二行只有留白时，播放线仍贯穿五线谱', async ({ page }) => {
  await openEditor(page)
  await page.getByLabel('加载示例').selectOption({ label: '旋律补写' })
  await button(page, '播放与试听').click()
  const progress = page.getByLabel('播放位置')
  const cursor = page.locator('.nk-playhead')
  await progress.press('ArrowRight')
  await expect(cursor).toHaveAttribute('data-bar', '1')
  const first = await cursor.boundingBox()
  await progress.press('End')
  await expect(cursor).toHaveAttribute('data-bar', '5')
  const last = await cursor.boundingBox()
  const barline = await page.locator('.screen [data-line]:not(rect)').last().boundingBox()
  expect(last!.y).toBeGreaterThan(first!.y + first!.height)
  expect(last!.y).toBeLessThanOrEqual(barline!.y)
  expect(last!.y + last!.height).toBeGreaterThanOrEqual(barline!.y + barline!.height)
})
