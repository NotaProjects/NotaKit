import { expect, test, type Page } from '@playwright/test'
import { readFile } from 'node:fs/promises'
import { createHash } from 'node:crypto'
import { unzipSync } from 'fflate'

const button = (page: Page, name: string) => page.getByRole('button', { name, exact: true })
async function load(page: Page, source: string) {
  await page.goto('/studio/')
  await button(page, '打开示例 溪边小曲').click()
  await page.keyboard.press('Control+i')
  const field = page.getByLabel('或粘贴 NotaScript')
  await field.fill('[nota title="练习",time=4/4] ' + source)
  await field.press('Control+Enter')
  await expect(page).toHaveTitle(/练习 · Nota Studio/)
  await button(page, '播放设置').click()
}

test('播放台可直接定位，选中变拍小节后以当前速度预备，试听与 WAV 下载相同', async ({ page }) => {
  await load(page, '!tempo(120) C4/1 | !toTime(6/8) R/2. | D4/2.')
  await expect(page.getByLabel('播放位置')).toBeEnabled()
  await button(page, '底栏节拍器').click()
  await expect(button(page, '节拍器')).toHaveAttribute('aria-pressed', 'true')
  await button(page, '节拍器').click()
  await button(page, '音量设置').click()
  await page.getByLabel('节拍器音量').press('End')
  await page.keyboard.press('Escape')
  await expect(page.getByLabel('节拍器音量')).toBeHidden()
  await page.getByLabel('播放速度').selectOption('1.5')
  await page.getByLabel('预备拍').selectOption({ index: 1 })
  await page.locator('rect[data-layer=staff]').nth(1).click()
  await button(page, '编辑').click()
  await page.getByRole('menuitem', { name: '选中所在小节' }).click()
  await button(page, '导出音频').click()
  const panel = page.getByRole('dialog')
  await panel.getByLabel('文件格式').selectOption('wav')
  await expect(panel.getByLabel('导出范围')).toHaveValue('selection')
  await panel.getByRole('button', { name: '试听', exact: true }).click()
  await expect(panel.getByLabel('试听位置')).toBeVisible()
  const digest = await panel.locator('audio').evaluate(async (el: HTMLAudioElement) => {
    const data = await (await fetch(el.src)).arrayBuffer()
    return Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', data)))
  })
  const download = page.waitForEvent('download')
  await button(page, '下载').click()
  const wav = await readFile(await (await download).path())
  expect(createHash('sha256').update(wav).digest()).toEqual(Buffer.from(digest))
  const rate = wav.readUInt32LE(24)
  expect(wav.readUInt32LE(40) / (rate * 4)).toBeCloseTo(2)
  // 6/8 为两大拍。下一小节是休止，关闭全程节拍器后应当全静音。
  const peak = (from: number, to: number) => {
    let max = 0
    for (let i = Math.round(from * rate); i < to * rate; i++) max = Math.max(max, Math.abs(wav.readInt16LE(44 + 4*i)))
    return max
  }
  expect(peak(0, .1)).toBeGreaterThan(peak(.5, .6))
  expect(peak(.5, .6)).toBeGreaterThan(1000)
  expect(peak(.35, .49)).toBe(0)
  expect(peak(.85, 2)).toBe(0)
})

test('分声部 MP3 写入所选目录，不覆盖已有文件，无目录选择器时下载 ZIP', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, 'showDirectoryPicker', { configurable: true, value: () => navigator.storage.getDirectory() })
  })
  await load(page, '!voice(a){!tempo(120) C4/1} !voice(b){R/2 G3/2}')
  const folder = await page.evaluateHandle(() => navigator.storage.getDirectory())
  const existing = '练习-01 a.mp3'
  await folder.evaluate(async (dir, name) => {
    const writer = await (await dir.getFileHandle(name, { create: true })).createWritable()
    await writer.write('原录音')
    await writer.close()
  }, existing)
  const split = async () => {
    await button(page, '导出音频').click()
    await page.getByLabel('声部方式').selectOption({ index: 1 })
  }
  await split()
  await button(page, '选择文件夹…').click()
  await expect(page.getByRole('dialog')).toBeHidden()
  const result = await folder.evaluate(async (dir, name) => {
    const file = async (key: string) => (await dir.getFileHandle(key)).getFile()
    const context = new OfflineAudioContext(1, 1, 44100)
    const decode = async (key: string) => context.decodeAudioData(await (await file(key)).arrayBuffer())
    const a = await decode('练习-01 a (2).mp3')
    const b = await decode('练习-02 b.mp3')
    const audible = (audio: AudioBuffer) => audio.getChannelData(0).subarray(0, 22050).some(s => Math.abs(s) > .01)
    return [await (await file(name)).text(), a.length === b.length, audible(a), audible(b)]
  }, existing)
  expect(result).toEqual(['原录音', true, true, false])
  await page.evaluate(() => Object.defineProperty(window, 'showDirectoryPicker', { value: undefined }) && true)
  await split()
  const download = page.waitForEvent('download')
  await button(page, '下载 ZIP').click()
  const zip = unzipSync(await readFile(await (await download).path()))
  expect(Object.keys(zip).sort()).toEqual([existing, '练习-02 b.mp3'])
})

test('节拍强弱同时控制预备拍与全程节拍器', async ({ page }) => {
  await load(page, '!tempo(120) R/1')
  await button(page, '节拍器').click()
  await page.getByLabel('预备拍').selectOption({ index: 1 })
  const beats = []
  for (const mode of ['meter', 'strong', 'weak']) {
    await button(page, '导出音频').click()
    await page.getByLabel('文件格式').selectOption('wav')
    const accent = page.getByRole('dialog').getByLabel('节拍强弱')
    await expect(accent).toHaveValue('meter')
    await accent.selectOption(mode)
    const download = page.waitForEvent('download')
    await button(page, '下载').click()
    const wav = await readFile(await (await download).path())
    expect(wav.includes('Permission is hereby granted')).toBe(true)
    const step = wav.readUInt32LE(24) * 2
    beats.push(Array.from({ length: 8 }, (_, i) => {
      const start = 44 + i * step
      return createHash('sha256').update(wav.subarray(start, start + step)).digest('hex')
    }))
  }
  const [meter, strong, weak] = beats
  expect(meter[0]).not.toBe(meter[1])
  expect(strong).toEqual(Array(8).fill(meter[0]))
  expect(weak).toEqual(Array(8).fill(meter[1]))
  expect(meter.slice(4)).toEqual(meter.slice(0, 4))
})
